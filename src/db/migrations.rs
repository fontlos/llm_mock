//! 迁移列表. 只增不改: 新改动追加到 MIGRATIONS 末尾并提升 SCHEMA_VERSION

/// 一条按版本执行的迁移
pub struct Migration {
    pub version: i64,
    pub sql: &'static str,
}

/// meta 表是迁移基础设施, 每次启动先确保存在
pub const META_TABLE: &str = r#"
CREATE TABLE IF NOT EXISTS meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

/// 当前 schema 版本
pub const SCHEMA_VERSION: i64 = 2;

/// 迁移语句, version 必须严格递增
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        sql: r#"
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
"#,
    },
    Migration {
        version: 2,
        sql: r#"
ALTER TABLE rules ADD COLUMN reasoning_text TEXT NOT NULL DEFAULT '';
"#,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_version_matches_last_migration() {
        assert_eq!(
            MIGRATIONS.last().map(|item| item.version),
            Some(SCHEMA_VERSION)
        );
    }
}
