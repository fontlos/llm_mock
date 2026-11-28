//! 数据库层: 连接管理与 schema 初始化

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
        conn.execute_batch(migrations::ALL).await?;
        conn.execute(
            "INSERT INTO meta (key, value) VALUES (?, ?)
            ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            turso::params!["schema_version", migrations::SCHEMA_VERSION.to_string()],
        )
        .await?;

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
