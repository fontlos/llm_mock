//! /api/* 管理接口.

use salvo::prelude::*;
use serde_json::json;

use crate::api::{parse_body, with_db, write_error};
use crate::db::models::{RuleInput, RulePatch};
use crate::db::repo;
use crate::error::AppError;
use crate::protocol::ir::Protocol;

/// 从路径参数取规则 id.
fn rule_id(req: &Request) -> crate::error::Result<i64> {
    req.param::<i64>("id")
        .ok_or_else(|| AppError::bad_request("路径中的 id 不合法"))
}

#[handler]
pub async fn list(res: &mut Response) {
    with_db(res, |app| async move {
        let rules = repo::list(&app.db).await?;
        Ok(json!({ "rules": rules }))
    })
    .await;
}

#[handler]
pub async fn get_one(req: &mut Request, res: &mut Response) {
    let id = match rule_id(req) {
        Ok(id) => id,
        Err(err) => return write_error(res, &err, Protocol::OpenAi),
    };
    with_db(res, move |app| async move {
        let rule = repo::get(&app.db, id).await?;
        Ok(serde_json::to_value(rule)?)
    })
    .await;
}

#[handler]
pub async fn create(req: &mut Request, res: &mut Response) {
    let input = match parse_body::<RuleInput>(req).await {
        Ok(input) => input,
        Err(err) => return write_error(res, &err, Protocol::OpenAi),
    };
    with_db(res, move |app| async move {
        let rule = repo::create(&app.db, &input).await?;
        Ok(json!({ "rule": rule }))
    })
    .await;
}

#[handler]
pub async fn update(req: &mut Request, res: &mut Response) {
    let id = match rule_id(req) {
        Ok(id) => id,
        Err(err) => return write_error(res, &err, Protocol::OpenAi),
    };
    let input = match parse_body::<RuleInput>(req).await {
        Ok(input) => input,
        Err(err) => return write_error(res, &err, Protocol::OpenAi),
    };
    with_db(res, move |app| async move {
        let rule = repo::update(&app.db, id, &input).await?;
        Ok(json!({ "rule": rule }))
    })
    .await;
}

#[handler]
pub async fn patch(req: &mut Request, res: &mut Response) {
    let id = match rule_id(req) {
        Ok(id) => id,
        Err(err) => return write_error(res, &err, Protocol::OpenAi),
    };
    let patch = match parse_body::<RulePatch>(req).await {
        Ok(patch) => patch,
        Err(err) => return write_error(res, &err, Protocol::OpenAi),
    };
    with_db(res, move |app| async move {
        let existing = repo::get(&app.db, id).await?;
        let input = patch.merge(&existing);
        let rule = repo::update(&app.db, id, &input).await?;
        Ok(json!({ "rule": rule }))
    })
    .await;
}

#[handler]
pub async fn remove(req: &mut Request, res: &mut Response) {
    let id = match rule_id(req) {
        Ok(id) => id,
        Err(err) => return write_error(res, &err, Protocol::OpenAi),
    };
    with_db(res, move |app| async move {
        repo::delete(&app.db, id).await?;
        Ok(json!({ "deleted": id }))
    })
    .await;
}
