//! 后端 API

pub mod admin;
pub mod anthropic;
pub mod health;
pub mod openai;

use salvo::http::StatusCode;
use salvo::prelude::*;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use std::future::Future;

use crate::error::{AppError, Result};
use crate::state::{self, AppState};
use crate::web;

/// 路由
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
        .push(Router::with_path("v1/{**rest}").goal(api_not_found))
        .push(Router::with_path("{**rest}").get(web::assets))
        .get(web::index)
}

#[handler]
async fn api_not_found(res: &mut Response) {
    write_error(res, &AppError::not_found("接口不存在"));
}

/// 中立错误体, 只描述消息, 不带协议词汇.
fn error_body(err: &AppError) -> Value {
    json!({"error": {"message": err.message()}})
}

/// 写中立错误响应, 仅用于非 LLM 协议端点.
pub fn write_error(res: &mut Response, err: &AppError) {
    let status = StatusCode::from_u16(err.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    res.status_code(status);
    res.render(Json(error_body(err)));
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
            Err(err) => write_error(res, &err),
        },
        Err(err) => write_error(res, &err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_error_body_has_no_protocol_fields() {
        let body = error_body(&AppError::not_found("接口不存在"));
        assert_eq!(body["error"]["message"], "接口不存在");
        assert!(body["error"]["type"].is_null());
        assert!(body["type"].is_null());
    }
}
