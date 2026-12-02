//! 规则表的 CRUD

use turso::{Connection, Row};

use crate::db::Db;
use crate::db::models::{Rule, RuleInput, ToolCallSpec};
use crate::error::{AppError, Result};
use crate::utils;

/// 查询列顺序, 必须与 row_to_rule 一致
const COLUMNS: &str = "id, name, enabled, priority, protocol, model_pattern, last_user_contains, \
head_user_contains, turn_index, step_index, last_tool_name, message_count_min, message_count_max, \
headers_contains, response_text, reasoning_text, tool_calls, stop_kind, delay_ms, \
error_status, error_message, created_at, updated_at";

fn row_to_rule(row: &Row) -> Result<Rule> {
    let tool_calls_raw = row.get::<String>(16)?;
    let tool_calls =
        serde_json::from_str::<Vec<ToolCallSpec>>(&tool_calls_raw).unwrap_or_else(|err| {
            tracing::warn!("规则 tool_calls 解析失败, 按空处理: {err}");
            Vec::new()
        });

    Ok(Rule {
        id: row.get(0)?,
        name: row.get(1)?,
        enabled: row.get::<i64>(2)? != 0,
        priority: row.get(3)?,
        protocol: row.get(4)?,
        model_pattern: row.get(5)?,
        last_user_contains: row.get(6)?,
        head_user_contains: row.get(7)?,
        turn_index: row.get(8)?,
        step_index: row.get(9)?,
        last_tool_name: row.get(10)?,
        message_count_min: row.get(11)?,
        message_count_max: row.get(12)?,
        headers_contains: row.get(13)?,
        response_text: row.get(14)?,
        reasoning_text: row.get(15)?,
        tool_calls,
        stop_kind: row.get(17)?,
        delay_ms: row.get(18)?,
        error_status: row.get(19)?,
        error_message: row.get(20)?,
        created_at: row.get(21)?,
        updated_at: row.get(22)?,
    })
}

/// 全部规则, 按 priority 降序
pub async fn list(db: &Db) -> Result<Vec<Rule>> {
    let conn = db.conn().await;
    let sql = format!("SELECT {COLUMNS} FROM rules ORDER BY priority DESC, id ASC");
    let mut rows = conn.query(sql, turso::params![]).await?;

    let mut rules = Vec::new();
    while let Some(row) = rows.next().await? {
        rules.push(row_to_rule(&row)?);
    }
    Ok(rules)
}

/// 仅启用的规则, 匹配时使用
pub async fn list_enabled(db: &Db) -> Result<Vec<Rule>> {
    let conn = db.conn().await;
    let sql =
        format!("SELECT {COLUMNS} FROM rules WHERE enabled = 1 ORDER BY priority DESC, id ASC");
    let mut rows = conn.query(sql, turso::params![]).await?;

    let mut rules = Vec::new();
    while let Some(row) = rows.next().await? {
        rules.push(row_to_rule(&row)?);
    }
    Ok(rules)
}

async fn select_rule(conn: &Connection, id: i64) -> Result<Rule> {
    let sql = format!("SELECT {COLUMNS} FROM rules WHERE id = ?");
    let mut rows = conn.query(sql, turso::params![id]).await?;

    match rows.next().await? {
        Some(row) => row_to_rule(&row),
        None => Err(AppError::not_found(format!("规则 {id} 不存在"))),
    }
}

/// 按 id 取单条, 不存在返回 404
pub async fn get(db: &Db, id: i64) -> Result<Rule> {
    let conn = db.conn().await;
    select_rule(&conn, id).await
}

async fn last_insert_id(conn: &Connection) -> Result<i64> {
    let mut rows = conn
        .query("SELECT last_insert_rowid()", turso::params![])
        .await?;
    match rows.next().await? {
        Some(row) => Ok(row.get::<i64>(0)?),
        None => Err(AppError::Db("无法获取新插入行的 id".to_string())),
    }
}

async fn insert_rule(conn: &Connection, input: &RuleInput, now: i64) -> Result<i64> {
    conn.execute(
        "INSERT INTO rules (name, enabled, priority, protocol, model_pattern, last_user_contains, \
        head_user_contains, turn_index, step_index, last_tool_name, message_count_min, \
        message_count_max, headers_contains, response_text, reasoning_text, tool_calls, stop_kind, \
        delay_ms, error_status, error_message, created_at, updated_at) \
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        turso::params![
            input.name.trim(),
            i64::from(input.enabled),
            input.priority,
            input.protocol.as_str(),
            input.model_pattern.trim(),
            input.last_user_contains.as_str(),
            input.head_user_contains.as_str(),
            input.turn_index,
            input.step_index,
            input.last_tool_name.as_str(),
            input.message_count_min,
            input.message_count_max,
            input.headers_contains_json(),
            input.response_text.as_str(),
            input.reasoning_text.as_str(),
            input.tool_calls_json(),
            input.stop_kind.as_str(),
            input.delay_ms,
            input.error_status,
            input.error_message.as_str(),
            now,
            now
        ],
    )
    .await?;

    last_insert_id(conn).await
}

/// 新建规则
pub async fn create(db: &Db, input: &RuleInput) -> Result<Rule> {
    input.validate()?;
    let now = utils::timestamp();
    let conn = db.conn().await;
    let id = insert_rule(&conn, input, now).await?;
    select_rule(&conn, id).await
}

/// 批量新建规则, 全部校验通过后在同一事务里写入
pub async fn create_many(db: &Db, inputs: &[RuleInput]) -> Result<Vec<Rule>> {
    for input in inputs {
        input.validate()?;
    }
    if inputs.is_empty() {
        return Ok(Vec::new());
    }

    let now = utils::timestamp();
    let conn = db.conn().await;
    conn.execute("BEGIN", turso::params![]).await?;

    let mut ids = Vec::with_capacity(inputs.len());
    for input in inputs {
        match insert_rule(&conn, input, now).await {
            Ok(id) => ids.push(id),
            Err(err) => {
                let _ = conn.execute("ROLLBACK", turso::params![]).await;
                return Err(err);
            }
        }
    }

    let mut created = Vec::with_capacity(ids.len());
    for id in ids {
        match select_rule(&conn, id).await {
            Ok(rule) => created.push(rule),
            Err(err) => {
                let _ = conn.execute("ROLLBACK", turso::params![]).await;
                return Err(err);
            }
        }
    }

    conn.execute("COMMIT", turso::params![]).await?;
    Ok(created)
}

/// 全量更新规则
pub async fn update(db: &Db, id: i64, input: &RuleInput) -> Result<Rule> {
    input.validate()?;
    let now = utils::timestamp();
    let conn = db.conn().await;

    let changed = conn
        .execute(
            "UPDATE rules SET name = ?, enabled = ?, priority = ?, protocol = ?, \
            model_pattern = ?, last_user_contains = ?, head_user_contains = ?, turn_index = ?, \
            step_index = ?, last_tool_name = ?, message_count_min = ?, message_count_max = ?, \
            headers_contains = ?, response_text = ?, reasoning_text = ?, tool_calls = ?, \
            stop_kind = ?, delay_ms = ?, error_status = ?, error_message = ?, updated_at = ? \
            WHERE id = ?",
            turso::params![
                input.name.trim(),
                i64::from(input.enabled),
                input.priority,
                input.protocol.as_str(),
                input.model_pattern.trim(),
                input.last_user_contains.as_str(),
                input.head_user_contains.as_str(),
                input.turn_index,
                input.step_index,
                input.last_tool_name.as_str(),
                input.message_count_min,
                input.message_count_max,
                input.headers_contains_json(),
                input.response_text.as_str(),
                input.reasoning_text.as_str(),
                input.tool_calls_json(),
                input.stop_kind.as_str(),
                input.delay_ms,
                input.error_status,
                input.error_message.as_str(),
                now,
                id
            ],
        )
        .await?;

    if changed == 0 {
        return Err(AppError::not_found(format!("规则 {id} 不存在")));
    }
    drop(conn);
    get(db, id).await
}

/// 删除规则
pub async fn delete(db: &Db, id: i64) -> Result<()> {
    let conn = db.conn().await;
    let changed = conn
        .execute("DELETE FROM rules WHERE id = ?", turso::params![id])
        .await?;
    if changed == 0 {
        return Err(AppError::not_found(format!("规则 {id} 不存在")));
    }
    Ok(())
}
