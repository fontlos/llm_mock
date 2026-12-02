//! /api/* 管理接口

use salvo::prelude::*;
use serde::Deserialize;
use serde_json::json;

use crate::db::models::{RuleInput, RulePatch};
use crate::db::{logs, rules};
use crate::error::AppError;

use super::{parse_body, render_error, with_db};

/// 从路径参数取规则 id
fn rule_id(req: &Request) -> crate::error::Result<i64> {
    req.param::<i64>("id")
        .ok_or_else(|| AppError::bad_request("规则 id 不合法"))
}

/// 规则列表
#[handler]
pub async fn list(res: &mut Response) {
    with_db(res, |app| async move {
        let all_rules = rules::list(&app.db).await?;
        Ok(json!({ "rules": all_rules }))
    })
    .await;
}

/// 请求日志分页
#[handler]
pub async fn list_logs(req: &mut Request, res: &mut Response) {
    let (limit, offset) = logs::page(req.query("limit"), req.query("offset"));
    with_db(res, move |app| async move {
        let (entries, total) = logs::list(&app.db, limit, offset).await?;
        Ok(json!({
            "logs": entries,
            "total": total,
            "limit": limit,
            "offset": offset,
        }))
    })
    .await;
}

/// 清空请求日志
#[handler]
pub async fn clear_logs(res: &mut Response) {
    with_db(res, |app| async move {
        let deleted = logs::clear(&app.db).await?;
        Ok(json!({ "deleted": deleted }))
    })
    .await;
}

/// 导入文件, 支持 `{"rules": [...]}` 与裸数组两种形式
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum ImportPayload {
    Wrapped { rules: Vec<RuleInput> },
    Bare(Vec<RuleInput>),
}

impl ImportPayload {
    fn into_rules(self) -> Vec<RuleInput> {
        match self {
            Self::Wrapped { rules } => rules,
            Self::Bare(rules) => rules,
        }
    }
}

/// 导出全部规则
#[handler]
pub async fn export(res: &mut Response) {
    with_db(res, |app| async move {
        let all_rules = rules::list(&app.db).await?;
        let inputs = all_rules.iter().map(RuleInput::from).collect::<Vec<_>>();
        Ok(json!({
            "version": 1,
            "rules": inputs,
        }))
    })
    .await;
}

/// 导入规则, 逐条校验后批量写入
#[handler]
pub async fn import(req: &mut Request, res: &mut Response) {
    let payload = match parse_body::<ImportPayload>(req).await {
        Ok(payload) => payload,
        Err(err) => return render_error(res, &err),
    };
    let inputs = payload.into_rules();
    for (index, input) in inputs.iter().enumerate() {
        if let Err(err) = input.validate() {
            let err =
                AppError::bad_request(format!("第 {} 条规则不合法: {}", index + 1, err.message()));
            return render_error(res, &err);
        }
    }
    with_db(res, move |app| async move {
        let created = rules::create_many(&app.db, &inputs).await?;
        Ok(json!({
            "imported": created.len(),
            "rules": created,
        }))
    })
    .await;
}

/// 规则详情
#[handler]
pub async fn get_one(req: &mut Request, res: &mut Response) {
    let id = match rule_id(req) {
        Ok(id) => id,
        Err(err) => return render_error(res, &err),
    };
    with_db(res, move |app| async move {
        let rule = rules::get(&app.db, id).await?;
        Ok(serde_json::to_value(rule)?)
    })
    .await;
}

/// 创建规则
#[handler]
pub async fn create(req: &mut Request, res: &mut Response) {
    let input = match parse_body::<RuleInput>(req).await {
        Ok(input) => input,
        Err(err) => return render_error(res, &err),
    };
    with_db(res, move |app| async move {
        let rule = rules::create(&app.db, &input).await?;
        Ok(json!({ "rule": rule }))
    })
    .await;
}

/// 更新整条规则
#[handler]
pub async fn update(req: &mut Request, res: &mut Response) {
    let id = match rule_id(req) {
        Ok(id) => id,
        Err(err) => return render_error(res, &err),
    };
    let input = match parse_body::<RuleInput>(req).await {
        Ok(input) => input,
        Err(err) => return render_error(res, &err),
    };
    with_db(res, move |app| async move {
        let rule = rules::update(&app.db, id, &input).await?;
        Ok(json!({ "rule": rule }))
    })
    .await;
}

/// 修改部分规则
#[handler]
pub async fn patch(req: &mut Request, res: &mut Response) {
    let id = match rule_id(req) {
        Ok(id) => id,
        Err(err) => return render_error(res, &err),
    };
    let patch = match parse_body::<RulePatch>(req).await {
        Ok(patch) => patch,
        Err(err) => return render_error(res, &err),
    };
    with_db(res, move |app| async move {
        let existing = rules::get(&app.db, id).await?;
        let input = patch.merge(&existing);
        let rule = rules::update(&app.db, id, &input).await?;
        Ok(json!({ "rule": rule }))
    })
    .await;
}

/// 删除规则
#[handler]
pub async fn remove(req: &mut Request, res: &mut Response) {
    let id = match rule_id(req) {
        Ok(id) => id,
        Err(err) => return render_error(res, &err),
    };
    with_db(res, move |app| async move {
        rules::delete(&app.db, id).await?;
        Ok(json!({ "deleted": id }))
    })
    .await;
}
