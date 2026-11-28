//! 数据模型

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};

/// 一条固定响应规则
#[derive(Debug, Clone, Serialize, Deserialize)]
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
    /// 工具调用, JSON 数组
    pub tool_calls: Vec<ToolCallSpec>,
    /// 协议无关的停止条件, 渲染为对应协议的具体原因
    /// stop / tool_calls / length
    pub stop_kind: String,
    pub created_at: i64,
    pub updated_at: i64,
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

impl RulePatch {
    /// 把补丁合并到既有规则上, 得到可全量写入的入参
    pub fn merge(&self, rule: &Rule) -> RuleInput {
        RuleInput {
            name: self.name.clone().unwrap_or_else(|| rule.name.clone()),
            enabled: self.enabled.unwrap_or(rule.enabled),
            priority: self.priority.unwrap_or(rule.priority),
            protocol: self
                .protocol
                .clone()
                .unwrap_or_else(|| rule.protocol.clone()),
            model_pattern: self
                .model_pattern
                .clone()
                .unwrap_or_else(|| rule.model_pattern.clone()),
            user_contains: self
                .user_contains
                .clone()
                .unwrap_or_else(|| rule.user_contains.clone()),
            response_text: self
                .response_text
                .clone()
                .unwrap_or_else(|| rule.response_text.clone()),
            tool_calls: self
                .tool_calls
                .clone()
                .unwrap_or_else(|| rule.tool_calls.clone()),
            stop_kind: self
                .stop_kind
                .clone()
                .unwrap_or_else(|| rule.stop_kind.clone()),
        }
    }
}
