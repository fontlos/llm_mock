//! 健康检查

use salvo::prelude::*;
use serde_json::json;

use crate::db::rules;

use super::with_db;

#[handler]
pub async fn health(res: &mut Response) {
    with_db(res, |app| async move {
        Ok(json!({
            "status": "ok",
            "name": "llm_mock",
            "version": env!("CARGO_PKG_VERSION"),
            "uptime_secs": app.uptime_secs(),
            "rule_count": rules::list(&app.db).await?.len(),
        }))
    })
    .await;
}
