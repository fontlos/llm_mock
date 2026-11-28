//! 错误处理

use std::fmt;

/// 应用错误
#[derive(Debug)]
pub enum AppError {
    /// 请求参数不合法, 400
    BadRequest(String),
    /// 资源不存在, 404
    NotFound(String),
    /// 数据库或内部错误, 500
    Db(String),
}

pub type Result<T> = std::result::Result<T, AppError>;

impl AppError {
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::BadRequest(message.into())
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound(message.into())
    }

    pub fn db(message: impl Into<String>) -> Self {
        Self::Db(message.into())
    }

    /// 对应的 HTTP 状态码
    pub fn status(&self) -> u16 {
        match self {
            Self::BadRequest(_) => 400,
            Self::NotFound(_) => 404,
            Self::Db(_) => 500,
        }
    }

    /// 协议无关的错误类型字符串
    pub fn kind(&self) -> &'static str {
        match self {
            Self::BadRequest(_) => "invalid_request_error",
            Self::NotFound(_) => "not_found_error",
            Self::Db(_) => "internal_error",
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Self::BadRequest(message) | Self::NotFound(message) | Self::Db(message) => message,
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
