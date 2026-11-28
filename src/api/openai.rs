//! OpenAI 兼容接口.

use salvo::http::{HeaderValue, StatusCode};
use salvo::prelude::*;
use serde_json::{Value, json};

use crate::db::rules;
use crate::engine;
use crate::error::AppError;
use crate::protocol::ir::Protocol;
use crate::protocol::openai;
use crate::protocol::openai::ChatRequest;
use crate::state;

use super::parse_body;

#[handler]
pub async fn chat_completions(req: &mut Request, res: &mut Response) {
    // 解析请求
    let raw = match parse_body::<Value>(req).await {
        Ok(raw) => raw,
        Err(err) => return openai::render_error(res, &err),
    };
    let request: ChatRequest = match serde_json::from_value(raw) {
        Ok(request) => request,
        Err(err) => {
            let err = AppError::bad_request(format!("请求体解析失败: {err}"));
            return openai::render_error(res, &err);
        }
    };
    let input = request.into_input();

    // 选择规则
    let app = match state::try_app() {
        Ok(app) => app,
        Err(err) => return openai::render_error(res, &err),
    };
    let rule = match engine::pick_rule(&app.db, Protocol::OpenAi, &input).await {
        Ok(rule) => rule,
        Err(err) => return openai::render_error(res, &err),
    };

    // 执行规则
    let output = engine::rule_to_output(rule.as_ref(), &input);
    if input.stream {
        let events = openai::render_stream(&input, &output, app.stream_chunk_size);
        // 先设置 content-type, 流式体由通道逐块写出
        res.headers_mut().insert(
            "content-type",
            HeaderValue::from_static("text/event-stream"),
        );
        res.headers_mut()
            .insert("cache-control", HeaderValue::from_static("no-cache"));
        super::stream_body(res, events, app.stream_interval);
    } else {
        res.status_code(StatusCode::OK);
        res.render(Json(openai::render(&input, &output)));
    }
}

#[handler]
pub async fn models(res: &mut Response) {
    let app = match state::try_app() {
        Ok(app) => app,
        Err(err) => return openai::render_error(res, &err),
    };
    let mut ids = vec!["llm-mock".to_string()];
    if let Ok(rule_list) = rules::list(&app.db).await {
        for rule in rule_list {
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
