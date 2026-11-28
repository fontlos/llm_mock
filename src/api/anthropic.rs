//! Anthropic 兼容接口.

use salvo::http::{HeaderValue, StatusCode};
use salvo::prelude::*;
use serde_json::Value;

use crate::api::{parse_body, write_error};
use crate::engine;
use crate::protocol::anthropic as anthropic_protocol;
use crate::protocol::anthropic::MessagesRequest;
use crate::protocol::ir::Protocol;
use crate::state;

#[handler]
pub async fn messages(req: &mut Request, res: &mut Response) {
    let raw = match parse_body::<Value>(req).await {
        Ok(raw) => raw,
        Err(err) => return write_error(res, &err, Protocol::Anthropic),
    };
    let request: MessagesRequest = match serde_json::from_value(raw) {
        Ok(request) => request,
        Err(err) => {
            let err = crate::error::AppError::bad_request(format!("请求体解析失败: {err}"));
            return write_error(res, &err, Protocol::Anthropic);
        }
    };
    let input = request.into_input();

    let app = match state::try_app() {
        Ok(app) => app,
        Err(err) => return write_error(res, &err, Protocol::Anthropic),
    };

    let rule = match engine::pick_rule(&app.db, Protocol::Anthropic, &input).await {
        Ok(rule) => rule,
        Err(err) => return write_error(res, &err, Protocol::Anthropic),
    };
    let output = engine::rule_to_output(rule.as_ref(), &input);

    if input.stream {
        let body = anthropic_protocol::render_stream(&input, &output);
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
        res.render(Json(anthropic_protocol::render(&input, &output)));
    }
}
