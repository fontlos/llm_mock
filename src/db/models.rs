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
    /// 当前轮次的 user 文本包含该子串才命中, 空串表示不限
    pub last_user_contains: String,
    /// 第一条 user 消息包含该子串才命中, 空串表示不限
    pub head_user_contains: String,
    /// 用户轮次, 0 开始, -1 表示不限
    pub turn_index: i64,
    /// 当前用户轮次内已完成的工具步数, 0 开始, -1 表示不限
    pub step_index: i64,
    /// 上一步工具名 glob, 空串表示不限
    pub last_tool_name: String,
    /// 非 system 消息数下限
    pub message_count_min: i64,
    /// 非 system 消息数上限, -1 表示不限
    pub message_count_max: i64,
    /// 请求头匹配条件, JSON 对象, 空对象表示不限
    pub headers_contains: String,
    /// 响应文本
    pub response_text: String,
    /// 思考内容, 空串表示不输出
    pub reasoning_text: String,
    /// 工具调用, JSON 数组
    pub tool_calls: Vec<ToolCallSpec>,
    /// 协议无关的停止条件, 渲染为对应协议的具体原因
    /// stop / tool_calls / length
    pub stop_kind: String,
    /// 命中后延迟毫秒数
    pub delay_ms: i64,
    /// 非 0 时注入该 HTTP 状态码的错误
    pub error_status: i64,
    /// 注入错误的 message, 空串使用默认文案
    pub error_message: String,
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

/// 新建或全量更新规则的入参, 同时用于导入导出
#[derive(Debug, Clone, Serialize, Deserialize)]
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
    #[serde(default, alias = "user_contains")]
    pub last_user_contains: String,
    #[serde(default)]
    pub head_user_contains: String,
    #[serde(default = "default_negative_one")]
    pub turn_index: i64,
    #[serde(default = "default_negative_one", alias = "tool_round")]
    pub step_index: i64,
    #[serde(default)]
    pub last_tool_name: String,
    #[serde(default)]
    pub message_count_min: i64,
    #[serde(default = "default_negative_one")]
    pub message_count_max: i64,
    #[serde(default = "default_headers")]
    pub headers_contains: String,
    #[serde(default)]
    pub response_text: String,
    #[serde(default)]
    pub reasoning_text: String,
    #[serde(default)]
    pub tool_calls: Vec<ToolCallSpec>,
    #[serde(default = "default_stop_kind")]
    pub stop_kind: String,
    #[serde(default)]
    pub delay_ms: i64,
    #[serde(default)]
    pub error_status: i64,
    #[serde(default)]
    pub error_message: String,
}

/// 部分更新入参, 只覆盖出现的字段
#[derive(Debug, Clone, Default, Deserialize)]
pub struct RulePatch {
    pub name: Option<String>,
    pub enabled: Option<bool>,
    pub priority: Option<i64>,
    pub protocol: Option<String>,
    pub model_pattern: Option<String>,
    #[serde(alias = "user_contains")]
    pub last_user_contains: Option<String>,
    pub head_user_contains: Option<String>,
    pub turn_index: Option<i64>,
    #[serde(alias = "tool_round")]
    pub step_index: Option<i64>,
    pub last_tool_name: Option<String>,
    pub message_count_min: Option<i64>,
    pub message_count_max: Option<i64>,
    pub headers_contains: Option<String>,
    pub response_text: Option<String>,
    pub reasoning_text: Option<String>,
    pub tool_calls: Option<Vec<ToolCallSpec>>,
    pub stop_kind: Option<String>,
    pub delay_ms: Option<i64>,
    pub error_status: Option<i64>,
    pub error_message: Option<String>,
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

fn default_negative_one() -> i64 {
    -1
}

fn default_headers() -> String {
    "{}".to_string()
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
        if !self.tool_calls.is_empty() && self.stop_kind != "tool_calls" {
            return Err(AppError::bad_request(
                "tool_calls 非空时 stop_kind 必须是 tool_calls",
            ));
        }
        if self.turn_index < -1 {
            return Err(AppError::bad_request("turn_index 必须 >= -1"));
        }
        if self.step_index < -1 {
            return Err(AppError::bad_request("step_index 必须 >= -1"));
        }
        if self.message_count_min < 0 {
            return Err(AppError::bad_request("message_count_min 必须 >= 0"));
        }
        if self.message_count_max != -1 && self.message_count_max < self.message_count_min {
            return Err(AppError::bad_request(
                "message_count_max 必须是 -1 或 >= message_count_min",
            ));
        }
        if self.delay_ms < 0 {
            return Err(AppError::bad_request("delay_ms 必须 >= 0"));
        }
        if self.error_status != 0 && !(400..=599).contains(&self.error_status) {
            return Err(AppError::bad_request("error_status 必须是 0 或 400..=599"));
        }
        if !self.headers_contains.trim().is_empty() {
            let value: serde_json::Value =
                serde_json::from_str(&self.headers_contains).map_err(|err| {
                    AppError::bad_request(format!("headers_contains 不是合法 JSON: {err}"))
                })?;
            let Some(map) = value.as_object() else {
                return Err(AppError::bad_request("headers_contains 必须是 JSON 对象"));
            };
            for (name, value) in map {
                if !value.is_string() {
                    return Err(AppError::bad_request(format!(
                        "headers_contains.{name} 必须是字符串"
                    )));
                }
            }
        }
        Ok(())
    }

    /// headers_contains 写入数据库的规范形式, 空串按空对象处理
    pub fn headers_contains_json(&self) -> &str {
        if self.headers_contains.trim().is_empty() {
            "{}"
        } else {
            self.headers_contains.trim()
        }
    }

    /// tool_calls 序列化为 JSON 文本, 写入数据库
    pub fn tool_calls_json(&self) -> String {
        serde_json::to_string(&self.tool_calls).unwrap_or_else(|_| "[]".to_string())
    }
}

impl From<&Rule> for RuleInput {
    fn from(rule: &Rule) -> Self {
        Self {
            name: rule.name.clone(),
            enabled: rule.enabled,
            priority: rule.priority,
            protocol: rule.protocol.clone(),
            model_pattern: rule.model_pattern.clone(),
            last_user_contains: rule.last_user_contains.clone(),
            head_user_contains: rule.head_user_contains.clone(),
            turn_index: rule.turn_index,
            step_index: rule.step_index,
            last_tool_name: rule.last_tool_name.clone(),
            message_count_min: rule.message_count_min,
            message_count_max: rule.message_count_max,
            headers_contains: rule.headers_contains.clone(),
            response_text: rule.response_text.clone(),
            reasoning_text: rule.reasoning_text.clone(),
            tool_calls: rule.tool_calls.clone(),
            stop_kind: rule.stop_kind.clone(),
            delay_ms: rule.delay_ms,
            error_status: rule.error_status,
            error_message: rule.error_message.clone(),
        }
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
            last_user_contains: pick(&self.last_user_contains, &rule.last_user_contains),
            head_user_contains: pick(&self.head_user_contains, &rule.head_user_contains),
            turn_index: self.turn_index.unwrap_or(rule.turn_index),
            step_index: self.step_index.unwrap_or(rule.step_index),
            last_tool_name: pick(&self.last_tool_name, &rule.last_tool_name),
            message_count_min: self.message_count_min.unwrap_or(rule.message_count_min),
            message_count_max: self.message_count_max.unwrap_or(rule.message_count_max),
            headers_contains: pick(&self.headers_contains, &rule.headers_contains),
            response_text: pick(&self.response_text, &rule.response_text),
            reasoning_text: pick(&self.reasoning_text, &rule.reasoning_text),
            tool_calls: pick(&self.tool_calls, &rule.tool_calls),
            stop_kind: pick(&self.stop_kind, &rule.stop_kind),
            delay_ms: self.delay_ms.unwrap_or(rule.delay_ms),
            error_status: self.error_status.unwrap_or(rule.error_status),
            error_message: pick(&self.error_message, &rule.error_message),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parse(value: serde_json::Value) -> RuleInput {
        serde_json::from_value(value).expect("RuleInput 应能解析")
    }

    #[test]
    fn defaults_are_unrestricted() {
        let rule = parse(json!({ "name": "default" }));
        assert_eq!(rule.turn_index, -1);
        assert_eq!(rule.step_index, -1);
        assert_eq!(rule.message_count_min, 0);
        assert_eq!(rule.message_count_max, -1);
        assert_eq!(rule.headers_contains, "{}");
        assert_eq!(rule.delay_ms, 0);
        assert_eq!(rule.error_status, 0);
        assert!(rule.validate().is_ok());
    }

    #[test]
    fn legacy_fields_are_aliased() {
        let rule = parse(json!({
            "name": "legacy",
            "user_contains": "旧链头",
            "tool_round": 2
        }));
        assert_eq!(rule.last_user_contains, "旧链头");
        assert_eq!(rule.step_index, 2);
    }

    #[test]
    fn tool_calls_require_tool_calls_stop_kind() {
        let bad = parse(json!({
            "name": "bad",
            "tool_calls": [{ "name": "fl_bash" }],
            "stop_kind": "stop"
        }));
        assert!(bad.validate().is_err());

        let good = parse(json!({
            "name": "good",
            "tool_calls": [{ "name": "fl_bash" }],
            "stop_kind": "tool_calls"
        }));
        assert!(good.validate().is_ok());
    }

    #[test]
    fn scenario_ranges_are_checked() {
        let bad_turn = parse(json!({ "name": "r", "turn_index": -2 }));
        assert!(bad_turn.validate().is_err());

        let bad_step = parse(json!({ "name": "r", "step_index": -2 }));
        assert!(bad_step.validate().is_err());

        let bad_max = parse(json!({
            "name": "r",
            "message_count_min": 3,
            "message_count_max": 2
        }));
        assert!(bad_max.validate().is_err());

        let open_max = parse(json!({
            "name": "r",
            "message_count_min": 3,
            "message_count_max": -1
        }));
        assert!(open_max.validate().is_ok());

        let bad_delay = parse(json!({ "name": "r", "delay_ms": -1 }));
        assert!(bad_delay.validate().is_err());
    }

    #[test]
    fn error_status_must_be_valid_http_code() {
        for status in [399, 600] {
            let rule = parse(json!({ "name": "r", "error_status": status }));
            assert!(rule.validate().is_err(), "{status} 应被拒绝");
        }
        for status in [400, 429, 599] {
            let rule = parse(json!({ "name": "r", "error_status": status }));
            assert!(rule.validate().is_ok(), "{status} 应被接受");
        }
    }

    #[test]
    fn serialized_input_can_be_imported_again() {
        let input = parse(json!({
            "name": "chain",
            "head_user_contains": "查一下天气",
            "turn_index": 0,
            "step_index": 1,
            "tool_calls": [{ "name": "fl_bash", "arguments": { "cmd": "ls" } }],
            "stop_kind": "tool_calls",
            "delay_ms": 10,
        }));
        let text = serde_json::to_string(&input).expect("RuleInput 应能序列化");
        let back = parse(serde_json::from_str(&text).expect("导出的 JSON 应能解析"));
        assert_eq!(back.name, "chain");
        assert_eq!(back.turn_index, 0);
        assert_eq!(back.step_index, 1);
        assert_eq!(back.tool_calls[0].name, "fl_bash");
        assert_eq!(back.stop_kind, "tool_calls");
        assert_eq!(back.delay_ms, 10);
    }

    #[test]
    fn headers_contains_must_be_string_object() {
        let ok = parse(json!({
            "name": "r",
            "headers_contains": "{\"X-Scenario\":\"chain-a\"}"
        }));
        assert!(ok.validate().is_ok());

        let empty = parse(json!({ "name": "r", "headers_contains": "  " }));
        assert!(empty.validate().is_ok());
        assert_eq!(empty.headers_contains_json(), "{}");

        let array = parse(json!({ "name": "r", "headers_contains": "[]" }));
        assert!(array.validate().is_err());

        let non_string = parse(json!({ "name": "r", "headers_contains": "{\"x\":1}" }));
        assert!(non_string.validate().is_err());

        let invalid = parse(json!({ "name": "r", "headers_contains": "not-json" }));
        assert!(invalid.validate().is_err());
    }
}
