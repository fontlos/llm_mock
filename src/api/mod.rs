//! HTTP 路由与共用工具.

pub mod admin;
pub mod anthropic;
pub mod health;
pub mod openai;

use std::future::Future;

use salvo::http::StatusCode;
use salvo::prelude::*;
use serde::de::DeserializeOwned;
use serde_json::json;

use crate::error::{AppError, Result};
use crate::protocol::ir::Protocol;
use crate::state::{self, AppState};
use crate::web;

/// 全部路由.
pub fn router() -> Router {
    Router::new()
        .push(Router::with_path("api/health").get(health::health))
        .push(
            Router::with_path("api/rules")
                .get(admin::list)
                .post(admin::create),
        )
        .push(
            Router::with_path("api/rules/{id}")
                .get(admin::get_one)
                .put(admin::update)
                .patch(admin::patch)
                .delete(admin::remove),
        )
        .push(Router::with_path("v1/chat/completions").post(openai::chat_completions))
        .push(Router::with_path("v1/messages").post(anthropic::messages))
        .push(Router::with_path("v1/models").get(openai::models))
        .push(Router::with_path("api/{**rest}").goal(api_not_found))
        .push(Router::with_path("{**rest}").get(web::assets))
        .get(web::index)
}

#[handler]
async fn api_not_found(res: &mut Response) {
    write_error(res, &AppError::not_found("接口不存在"), Protocol::OpenAi);
}

/// 按协议写错误响应.
pub fn write_error(res: &mut Response, err: &AppError, protocol: Protocol) {
    let status = StatusCode::from_u16(err.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    res.status_code(status);

    let body = match protocol {
        Protocol::OpenAi => json!({
            "error": {
                "message": err.message(),
                "type": err.kind(),
                "param": null,
                "code": null,
            }
        }),
        Protocol::Anthropic => json!({
            "type": "error",
            "error": {"type": err.kind(), "message": err.message()},
        }),
    };
    res.render(Json(body));
}

/// 读取并解析 JSON 请求体, 不依赖 content-type.
pub async fn parse_body<T: DeserializeOwned>(req: &mut Request) -> Result<T> {
    let bytes = req
        .payload()
        .await
        .map_err(|err| AppError::bad_request(format!("读取请求体失败: {err}")))?;
    serde_json::from_slice(bytes)
        .map_err(|err| AppError::bad_request(format!("请求体解析失败: {err}")))
}

/// 统一处理: 取全局状态 -> 执行 -> 渲染 JSON 或错误.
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
            Err(err) => write_error(res, &err, Protocol::OpenAi),
        },
        Err(err) => write_error(res, &err, Protocol::OpenAi),
    }
}
