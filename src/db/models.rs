//! 数据模型

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};

/// 一条固定响应规则
#[derive(Debug, Clone, Serialize)]
pub struct Rule {
    /// 数据库自增 id
    pub id: i64,
    /// 规则名称, 用于管理界面显示
    pub name: String,
    /// 是否启用
    pub enabled: bool,
    /// 优先级, 数值越大优先级越高
    pub priority: i64,
    /// any / openai / anthropic
    pub protocol: String,
    /// glob, 例如 "*" 或 "gpt-4*"
    pub model_pattern: String,
    /// 任一消息文本包含该子串才命中, 空串表示不限
    pub user_contains: String,
    /// 响应文本
    pub response_text: String,
    /// 思考内容, 空串表示不输出
    pub reasoning_text: String,
    /// 工具调用, JSON 数组
    pub tool_calls: Vec<ToolCallSpec>,
    /// 协议无关的停止条件, 渲染为对应协议的具体原因
    /// stop / tool_calls / length
    pub stop_kind: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// 一条请求日志, 只序列化给 Dashboard
#[derive(Debug, Clone, Serialize)]
pub struct RequestLog {
    pub id: i64,
    pub created_at: i64,
    pub protocol: String,
    pub model: String,
    /// 命中的规则 id, 未命中为 None
    pub rule_id: Option<i64>,
    pub rule_name: String,
    pub stream: bool,
    pub status: i64,
    pub duration_ms: i64,
    pub request_summary: String,
    pub response_summary: String,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
}

/// 待写入的请求日志
#[derive(Debug, Clone)]
pub struct NewRequestLog {
    pub protocol: String,
    pub model: String,
    pub rule_id: Option<i64>,
    pub rule_name: String,
    pub stream: bool,
    pub status: i64,
    pub duration_ms: i64,
    pub request_summary: String,
    pub response_summary: String,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
}

/// 工具调用
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallSpec {
    pub name: String,
    /// 工具参数, 默认空对象
    #[serde(default)]
    pub arguments: serde_json::Value,
}

/// 新建或全量更新规则的入参
#[derive(Debug, Clone, Deserialize)]
pub struct RuleInput {
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub priority: i64,
    #[serde(default = "default_protocol")]
    pub protocol: String,
    #[serde(default = "default_pattern")]
    pub model_pattern: String,
    #[serde(default)]
    pub user_contains: String,
    #[serde(default)]
    pub response_text: String,
    #[serde(default)]
    pub reasoning_text: String,
    #[serde(default)]
    pub tool_calls: Vec<ToolCallSpec>,
    #[serde(default = "default_stop_kind")]
    pub stop_kind: String,
}

/// 部分更新入参, 只覆盖出现的字段
#[derive(Debug, Clone, Default, Deserialize)]
pub struct RulePatch {
    pub name: Option<String>,
    pub enabled: Option<bool>,
    pub priority: Option<i64>,
    pub protocol: Option<String>,
    pub model_pattern: Option<String>,
    pub user_contains: Option<String>,
    pub response_text: Option<String>,
    pub reasoning_text: Option<String>,
    pub tool_calls: Option<Vec<ToolCallSpec>>,
    pub stop_kind: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_protocol() -> String {
    "any".to_string()
}

fn default_pattern() -> String {
    "*".to_string()
}

fn default_stop_kind() -> String {
    "stop".to_string()
}

impl RuleInput {
    /// 校验字段取值, 失败返回 400
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(AppError::bad_request("name 不能为空"));
        }
        if !matches!(self.protocol.as_str(), "any" | "openai" | "anthropic") {
            return Err(AppError::bad_request(
                "protocol 只能是 any / openai / anthropic",
            ));
        }
        if !matches!(self.stop_kind.as_str(), "stop" | "tool_calls" | "length") {
            return Err(AppError::bad_request(
                "stop_kind 只能是 stop / tool_calls / length",
            ));
        }
        if self.model_pattern.trim().is_empty() {
            return Err(AppError::bad_request("model_pattern 不能为空"));
        }
        Ok(())
    }

    /// tool_calls 序列化为 JSON 文本, 写入数据库
    pub fn tool_calls_json(&self) -> String {
        serde_json::to_string(&self.tool_calls).unwrap_or_else(|_| "[]".to_string())
    }
}

/// 补丁字段优先
fn pick<T: Clone>(patch: &Option<T>, base: &T) -> T {
    patch.clone().unwrap_or_else(|| base.clone())
}

impl RulePatch {
    /// 把补丁合并到既有规则上, 得到可全量写入的入参
    pub fn merge(&self, rule: &Rule) -> RuleInput {
        RuleInput {
            name: pick(&self.name, &rule.name),
            enabled: self.enabled.unwrap_or(rule.enabled),
            priority: self.priority.unwrap_or(rule.priority),
            protocol: pick(&self.protocol, &rule.protocol),
            model_pattern: pick(&self.model_pattern, &rule.model_pattern),
            user_contains: pick(&self.user_contains, &rule.user_contains),
            response_text: pick(&self.response_text, &rule.response_text),
            reasoning_text: pick(&self.reasoning_text, &rule.reasoning_text),
            tool_calls: pick(&self.tool_calls, &rule.tool_calls),
            stop_kind: pick(&self.stop_kind, &rule.stop_kind),
        }
    }
}
