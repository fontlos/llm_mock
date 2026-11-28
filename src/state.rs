//! 全局运行状态

use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

use crate::db::Db;
use crate::error::{AppError, Result};

/// 全局共享状态
pub struct AppState {
    pub db: Db,
    pub started_at: SystemTime,
    /// 流式文本每块的字符数
    pub stream_chunk_size: usize,
    /// 流式事件之间的间隔
    pub stream_interval: Duration,
}

impl AppState {
    pub fn new(db: Db, stream_chunk_size: usize, stream_interval_ms: u64) -> Self {
        Self {
            db,
            started_at: SystemTime::now(),
            stream_chunk_size,
            stream_interval: Duration::from_millis(stream_interval_ms),
        }
    }

    /// 已运行秒数
    pub fn uptime_secs(&self) -> u64 {
        SystemTime::now()
            .duration_since(self.started_at)
            .map(|dur| dur.as_secs())
            .unwrap_or(0)
    }
}

static STATE: OnceLock<AppState> = OnceLock::new();

/// 初始化全局状态
pub fn init(state: AppState) {
    let _ = STATE.set(state);
}

// TODO: 用 OnceLock 而不是 salvo 的 affix-state, 是为了少一个 feature
// 代价是测试必须先 init 且不能多实例. 替换条件: 需要并行测试或多实例部署时改为请求级注入
pub fn try_app() -> Result<&'static AppState> {
    STATE
        .get()
        .ok_or_else(|| AppError::db("AppState 尚未初始化"))
}
