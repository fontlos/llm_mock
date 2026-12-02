//! Anthropic 兼容接口.

use std::time::Instant;

use salvo::http::{HeaderValue, StatusCode};
use salvo::prelude::*;
use serde_json::Value;

use crate::engine;
use crate::error::AppError;
use crate::protocol::anthropic;
use crate::protocol::anthropic::MessagesRequest;
use crate::protocol::ir::Protocol;
use crate::state;

use super::{logs, parse_body, request_headers};

#[handler]
pub async fn messages(req: &mut Request, res: &mut Response) {
    let started = Instant::now();
    let app = match state::try_app() {
        Ok(app) => app,
        Err(err) => return anthropic::render_error(res, &err),
    };

    // 解析请求
    let raw = match parse_body::<Value>(req).await {
        Ok(raw) => raw,
        Err(err) => {
            logs::record_error(
                app,
                Protocol::Anthropic,
                "",
                false,
                err.status(),
                started.elapsed(),
                err.message(),
            )
            .await;
            return anthropic::render_error(res, &err);
        }
    };
    // 解析失败时仍尽量记录模型与 stream 字段
    let fallback_model = raw
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let fallback_stream = raw.get("stream").and_then(Value::as_bool).unwrap_or(false);
    let request: MessagesRequest = match serde_json::from_value(raw) {
        Ok(request) => request,
        Err(err) => {
            let err = AppError::bad_request(format!("请求体解析失败: {err}"));
            logs::record_error(
                app,
                Protocol::Anthropic,
                &fallback_model,
                fallback_stream,
                err.status(),
                started.elapsed(),
                err.message(),
            )
            .await;
            return anthropic::render_error(res, &err);
        }
    };
    let input = request.into_input();

    // 选择规则
    let headers = request_headers(req);
    let rule = match engine::pick_rule(&app.db, Protocol::Anthropic, &input, &headers).await {
        Ok(rule) => rule,
        Err(err) => {
            logs::record_error(
                app,
                Protocol::Anthropic,
                &input.model,
                input.stream,
                err.status(),
                started.elapsed(),
                err.message(),
            )
            .await;
            return anthropic::render_error(res, &err);
        }
    };

    // 延迟与错误注入
    if let Some(rule) = rule.as_ref() {
        engine::apply_delay(rule).await;
        if let Some(err) = engine::injected_error(rule) {
            logs::record_rule_error(
                app,
                Protocol::Anthropic,
                &input,
                rule,
                err.status(),
                started.elapsed(),
                err.message(),
            )
            .await;
            return anthropic::render_error(res, &err);
        }
    }

    // 执行规则
    let output = engine::rule_to_output(rule.as_ref(), &input);
    if input.stream {
        let events = anthropic::render_stream(&input, &output, app.stream_chunk_size);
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
        res.render(Json(anthropic::render(&input, &output)));
    }
    logs::record_success(
        app,
        Protocol::Anthropic,
        &input,
        rule.as_ref(),
        &output,
        StatusCode::OK.as_u16(),
        started.elapsed(),
    )
    .await;
}
