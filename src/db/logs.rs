//! 请求日志表的读写

use turso::Row;

use crate::db::Db;
use crate::db::models::{NewRequestLog, RequestLog};
use crate::error::Result;
use crate::utils;

/// 查询列顺序, 必须与 row_to_log 一致
const COLUMNS: &str = "id, created_at, protocol, model, rule_id, rule_name, stream, status, \
duration_ms, request_summary, response_summary, prompt_tokens, completion_tokens";

fn row_to_log(row: &Row) -> Result<RequestLog> {
    let raw_rule_id = row.get::<i64>(4)?;
    Ok(RequestLog {
        id: row.get(0)?,
        created_at: row.get(1)?,
        protocol: row.get(2)?,
        model: row.get(3)?,
        rule_id: (raw_rule_id != 0).then_some(raw_rule_id),
        rule_name: row.get(5)?,
        stream: row.get::<i64>(6)? != 0,
        status: row.get(7)?,
        duration_ms: row.get(8)?,
        request_summary: row.get(9)?,
        response_summary: row.get(10)?,
        prompt_tokens: row.get(11)?,
        completion_tokens: row.get(12)?,
    })
}

/// 写入一条请求日志
pub async fn insert(db: &Db, entry: &NewRequestLog) -> Result<()> {
    let conn = db.conn().await;
    conn.execute(
        "INSERT INTO request_logs (created_at, protocol, model, rule_id, rule_name, stream, \
        status, duration_ms, request_summary, response_summary, prompt_tokens, completion_tokens) \
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        turso::params![
            utils::timestamp(),
            entry.protocol.as_str(),
            entry.model.as_str(),
            entry.rule_id.unwrap_or(0),
            entry.rule_name.as_str(),
            i64::from(entry.stream),
            entry.status,
            entry.duration_ms,
            entry.request_summary.as_str(),
            entry.response_summary.as_str(),
            entry.prompt_tokens,
            entry.completion_tokens
        ],
    )
    .await?;
    Ok(())
}

/// 按 id 倒序分页查询, 返回 (日志, 总数)
pub async fn list(db: &Db, limit: i64, offset: i64) -> Result<(Vec<RequestLog>, i64)> {
    let conn = db.conn().await;

    let mut count_rows = conn
        .query("SELECT COUNT(*) FROM request_logs", turso::params![])
        .await?;
    let total = match count_rows.next().await? {
        Some(row) => row.get::<i64>(0)?,
        None => 0,
    };

    let sql = format!("SELECT {COLUMNS} FROM request_logs ORDER BY id DESC LIMIT ? OFFSET ?");
    let mut rows = conn.query(sql, turso::params![limit, offset]).await?;

    let mut logs = Vec::new();
    while let Some(row) = rows.next().await? {
        logs.push(row_to_log(&row)?);
    }
    Ok((logs, total))
}

/// 清空全部日志, 返回删除条数
pub async fn clear(db: &Db) -> Result<i64> {
    let conn = db.conn().await;
    let changed = conn
        .execute("DELETE FROM request_logs", turso::params![])
        .await?;
    Ok(changed as i64)
}

/// 分页参数校验, 避免越界查询
pub fn page(limit: Option<i64>, offset: Option<i64>) -> (i64, i64) {
    let limit = limit.unwrap_or(50).clamp(1, 200);
    let offset = offset.unwrap_or(0).max(0);
    (limit, offset)
}

/// 用于 Dashboard 的简短错误, 避免把过长 SQL 错误写进日志
pub fn short_error(message: &str) -> String {
    let mut chars = message.chars();
    let prefix: String = chars.by_ref().take(200).collect();
    if chars.next().is_some() {
        format!("{prefix}...")
    } else {
        prefix
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_uses_defaults_and_bounds() {
        assert_eq!(page(None, None), (50, 0));
        assert_eq!(page(Some(0), Some(-3)), (1, 0));
        assert_eq!(page(Some(999), Some(10)), (200, 10));
    }

    #[test]
    fn short_error_truncates_by_chars() {
        assert_eq!(short_error("abc"), "abc");
        assert!(short_error(&"a".repeat(201)).ends_with("..."));
    }
}
