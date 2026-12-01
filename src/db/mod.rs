//! 数据库层: 连接管理与 schema 初始化

pub mod logs;
pub mod migrations;
pub mod models;
pub mod rules;

use tokio::sync::Mutex;
use turso::{Builder, Connection, Database};

use crate::error::{AppError, Result};

/// 数据库句柄, 内部用单个连接串行化访问
pub struct Db {
    // 持有 Database 以便连接存活, 字段本身不直接使用
    _database: Database,
    conn: Mutex<Connection>,
}

/// 按 meta.schema_version 逐条执行未应用的迁移
async fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(migrations::META_TABLE).await?;
    let current = schema_version(conn).await?;
    if current > migrations::SCHEMA_VERSION {
        return Err(AppError::db(format!(
            "数据库 schema 版本 {current} 高于程序支持的 {}",
            migrations::SCHEMA_VERSION
        )));
    }

    for migration in migrations::MIGRATIONS {
        if migration.version <= current {
            continue;
        }
        // 版本号与迁移语句在同一事务里提交, 避免执行成功但版本没更新导致重复 ALTER
        let sql = format!(
            "BEGIN;\n{}\nINSERT INTO meta (key, value) VALUES ('schema_version', '{}') \
            ON CONFLICT(key) DO UPDATE SET value = excluded.value;\nCOMMIT;",
            migration.sql, migration.version
        );
        conn.execute_batch(&sql).await?;
        tracing::info!("Applied migration {}", migration.version);
    }
    Ok(())
}

/// 读取当前 schema 版本, 空库视为 0
async fn schema_version(conn: &Connection) -> Result<i64> {
    let mut rows = conn
        .query(
            "SELECT value FROM meta WHERE key = 'schema_version'",
            turso::params![],
        )
        .await?;
    let Some(row) = rows.next().await? else {
        return Ok(0);
    };
    let raw: String = row.get(0)?;
    raw.parse::<i64>()
        .map_err(|err| AppError::db(format!("无法解析 schema_version: {err}")))
}

impl Db {
    /// 打开或创建数据库并执行迁移
    pub async fn open(path: &str) -> Result<Self> {
        if let Some(parent) = std::path::Path::new(path).parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|err| {
                AppError::db(format!("Database directory creation failed: {err}"))
            })?;
        }

        let database = Builder::new_local(path).build().await?;
        let conn = database.connect()?;
        migrate(&conn).await?;

        tracing::info!("Database ready: {path}");
        Ok(Self {
            _database: database,
            conn: Mutex::new(conn),
        })
    }

    /// 获取连接守卫
    pub async fn conn(&self) -> tokio::sync::MutexGuard<'_, Connection> {
        self.conn.lock().await
    }
}

/// 当前 Unix 秒
/// TODO: 暂时和 state 里的拆开
pub fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|dur| dur.as_secs() as i64)
        .unwrap_or(0)
}
