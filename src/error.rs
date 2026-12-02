//! 错误处理

use std::fmt;

/// 应用错误
#[derive(Debug)]
pub enum AppError {
    /// 请求参数不合法, 400
    BadRequest(String),
    /// 资源不存在, 404
    NotFound(String),
    /// 请求体错误
    /// 请求体过大, 413
    Payload(String),
    /// 数据库或内部错误, 500
    Db(String),
    /// 规则注入的错误, 状态码由规则指定
    Injected(u16, String),
}

pub type Result<T> = std::result::Result<T, AppError>;

impl AppError {
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::BadRequest(message.into())
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound(message.into())
    }

    pub fn payload(message: impl Into<String>) -> Self {
        Self::Payload(message.into())
    }

    pub fn db(message: impl Into<String>) -> Self {
        Self::Db(message.into())
    }

    /// 规则注入的错误, status 由调用方保证在 400..=599
    pub fn injected(status: u16, message: impl Into<String>) -> Self {
        Self::Injected(status, message.into())
    }

    /// 对应的 HTTP 状态码
    pub fn status(&self) -> u16 {
        match self {
            Self::BadRequest(_) => 400,
            Self::NotFound(_) => 404,
            Self::Payload(_) => 413,
            Self::Db(_) => 500,
            Self::Injected(status, _) => *status,
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Self::BadRequest(message)
            | Self::NotFound(message)
            | Self::Payload(message)
            | Self::Db(message)
            | Self::Injected(_, message) => message,
        }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message())
    }
}

impl std::error::Error for AppError {}

impl From<turso::Error> for AppError {
    fn from(err: turso::Error) -> Self {
        Self::Db(format!("Database error: {err}"))
    }
}

impl From<serde_json::Error> for AppError {
    fn from(err: serde_json::Error) -> Self {
        Self::BadRequest(format!("JSON parsing error: {err}"))
    }
}
