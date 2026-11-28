//! 建表语句. 只增不改: 新改动追加到 ALL 末尾并提升 SCHEMA_VERSION.

/// 当前 schema 版本, 写入 meta 表.
pub const SCHEMA_VERSION: i64 = 1;

/// 全部迁移语句, 必须可重复执行.
pub const ALL: &str = r#"
CREATE TABLE IF NOT EXISTS meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS rules (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    name          TEXT    NOT NULL,
    enabled       INTEGER NOT NULL DEFAULT 1,
    priority      INTEGER NOT NULL DEFAULT 0,
    protocol      TEXT    NOT NULL DEFAULT 'any',
    model_pattern TEXT    NOT NULL DEFAULT '*',
    user_contains TEXT    NOT NULL DEFAULT '',
    response_text TEXT    NOT NULL DEFAULT '',
    tool_calls    TEXT    NOT NULL DEFAULT '[]',
    stop_kind     TEXT    NOT NULL DEFAULT 'stop',
    created_at    INTEGER NOT NULL DEFAULT 0,
    updated_at    INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_rules_enabled ON rules (enabled, priority DESC);
"#;
