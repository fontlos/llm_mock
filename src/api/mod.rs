//! 后端 API

pub mod admin;
pub mod anthropic;
pub mod health;
pub mod logs;
pub mod openai;

use salvo::http::ParseError;
use salvo::http::StatusCode;
use salvo::http::body::ResBody;
use salvo::http::request::SecureMaxSize;
use salvo::prelude::*;
use serde::de::DeserializeOwned;
use serde_json::json;

use std::future::Future;
use std::time::Duration;

use crate::error::{AppError, Result};
use crate::state::{self, AppState};
use crate::web;

/// 路由
pub fn router(max_body: usize) -> Router {
    Router::new()
        .hoop(SecureMaxSize::new(max_body))
        .push(Router::with_path("api/health").get(health::health))
        .push(
            Router::with_path("api/rules")
                .get(admin::list)
                .post(admin::create),
        )
        .push(Router::with_path("api/rules/export").get(admin::export))
        .push(Router::with_path("api/rules/import").post(admin::import))
        .push(
            Router::with_path("api/rules/{id}")
                .get(admin::get_one)
                .put(admin::update)
                .patch(admin::patch)
                .delete(admin::remove),
        )
        .push(
            Router::with_path("api/logs")
                .get(admin::list_logs)
                .delete(admin::clear_logs),
        )
        .push(Router::with_path("v1/chat/completions").post(openai::chat_completions))
        .push(Router::with_path("v1/messages").post(anthropic::messages))
        .push(Router::with_path("v1/models").get(openai::models))
        .push(Router::with_path("api/{**rest}").goal(api_not_found))
        .push(Router::with_path("v1/{**rest}").goal(api_not_found))
        .push(Router::with_path("{**rest}").get(web::assets))
}

#[handler]
async fn api_not_found(res: &mut Response) {
    render_error(res, &AppError::not_found("接口不存在"));
}

/// 一般 API 错误响应, 仅用于非 LLM 协议端点
pub fn render_error(res: &mut Response, err: &AppError) {
    let status = StatusCode::from_u16(err.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let error = json!({"error": {"message": err.message()}});
    res.status_code(status);
    res.render(Json(error));
}

/// 以 SSE 通道流式写出事件, 事件之间等待 `interval`, 模拟延迟
pub fn stream_body(res: &mut Response, events: Vec<String>, interval: Duration) {
    let (mut sender, body) = ResBody::channel();
    res.body(body);
    tokio::spawn(async move {
        for (index, event) in events.into_iter().enumerate() {
            if index > 0 && !interval.is_zero() {
                tokio::time::sleep(interval).await;
            }
            if sender.send_data(event).await.is_err() {
                break;
            }
        }
    });
}

/// 请求头转成 (名称, 值) 列表, 供规则匹配使用, 避免 engine 依赖 salvo 类型
pub fn request_headers(req: &Request) -> Vec<(String, String)> {
    req.headers()
        .iter()
        .map(|(name, value)| {
            (
                name.as_str().to_string(),
                value.to_str().unwrap_or_default().to_string(),
            )
        })
        .collect()
}

/// 读取并解析 JSON 请求体
pub async fn parse_body<T: DeserializeOwned>(req: &mut Request) -> Result<T> {
    let bytes = req.payload().await.map_err(|err| match err {
        ParseError::PayloadTooLarge => AppError::payload("请求体超过上限"),
        other => AppError::bad_request(format!("读取请求体失败: {other}")),
    })?;
    serde_json::from_slice(bytes)
        .map_err(|err| AppError::bad_request(format!("请求体解析失败: {err}")))
}

/// 统一数据库交互
pub async fn with_db<F, Fut>(res: &mut Response, handler: F)
where
    F: FnOnce(&'static AppState) -> Fut,
    Fut: Future<Output = Result<serde_json::Value>>,
{
    match state::try_app() {
        Ok(app) => match handler(app).await {
            Ok(body) => {
                res.status_code(StatusCode::OK);
                res.render(Json(body));
            }
            Err(err) => render_error(res, &err),
        },
        Err(err) => render_error(res, &err),
    }
}
