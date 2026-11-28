//! OpenAI 兼容接口.

use salvo::http::{HeaderValue, StatusCode};
use salvo::prelude::*;
use serde_json::{Value, json};

use crate::api::{parse_body, write_error};
use crate::engine;
use crate::protocol::ir::Protocol;
use crate::protocol::openai as openai_protocol;
use crate::protocol::openai::ChatRequest;
use crate::state;

#[handler]
pub async fn chat_completions(req: &mut Request, res: &mut Response) {
    let raw = match parse_body::<Value>(req).await {
        Ok(raw) => raw,
        Err(err) => return write_error(res, &err, Protocol::OpenAi),
    };
    let request: ChatRequest = match serde_json::from_value(raw) {
        Ok(request) => request,
        Err(err) => {
            let err = crate::error::AppError::bad_request(format!("请求体解析失败: {err}"));
            return write_error(res, &err, Protocol::OpenAi);
        }
    };
    let input = request.into_input();

    let app = match state::try_app() {
        Ok(app) => app,
        Err(err) => return write_error(res, &err, Protocol::OpenAi),
    };

    let rule = match engine::pick_rule(&app.db, Protocol::OpenAi, &input).await {
        Ok(rule) => rule,
        Err(err) => return write_error(res, &err, Protocol::OpenAi),
    };
    let output = engine::rule_to_output(rule.as_ref(), &input);

    if input.stream {
        let body = openai_protocol::render_stream(&input, &output);
        // 先设置 content-type, render 只在未设置时才写默认值.
        res.headers_mut().insert(
            "content-type",
            HeaderValue::from_static("text/event-stream"),
        );
        res.headers_mut()
            .insert("cache-control", HeaderValue::from_static("no-cache"));
        res.render(Text::Plain(body));
    } else {
        res.status_code(StatusCode::OK);
        res.render(Json(openai_protocol::render(&input, &output)));
    }
}

#[handler]
pub async fn models(res: &mut Response) {
    let app = match state::try_app() {
        Ok(app) => app,
        Err(err) => return write_error(res, &err, Protocol::OpenAi),
    };
    let mut ids = vec!["llm-mock".to_string()];
    if let Ok(rules) = crate::db::repo::list(&app.db).await {
        for rule in rules {
            let pattern = rule.model_pattern.trim().to_string();
            if !pattern.is_empty() && !pattern.contains('*') && !pattern.contains('?') {
                ids.push(pattern);
            }
        }
    }
    ids.sort();
    ids.dedup();

    res.status_code(StatusCode::OK);
    res.render(Json(json!({
        "object": "list",
        "data": ids.iter().map(|id| json!({
            "id": id,
            "object": "model",
            "owned_by": "llm_mock",
        })).collect::<Vec<_>>(),
    })));
}
