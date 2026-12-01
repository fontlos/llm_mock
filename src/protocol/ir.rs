//! 统一中间表示, 屏蔽 OpenAI / Anthropic 的差异

// TODO: 阶段一只消费 text / tool_calls / stop_kind 等字段, role / tool_call_id / tool_names
// 预留给阶段四的条件匹配, 因此先整体允许 dead_code. 替换条件: 阶段四实现工具与角色匹配后移除.

#![allow(dead_code)]

use serde_json::Value;

/// 请求协议
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    OpenAi,
    Anthropic,
}

impl Protocol {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
            Self::Anthropic => "anthropic",
        }
    }
}

/// 协议无关的结束原因
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopKind {
    Stop,
    ToolCalls,
    Length,
}

impl StopKind {
    pub fn parse(raw: &str) -> Self {
        match raw {
            "tool_calls" => Self::ToolCalls,
            "length" => Self::Length,
            _ => Self::Stop,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::ToolCalls => "tool_calls",
            Self::Length => "length",
        }
    }
}

/// 统一后的对话输入
#[derive(Debug, Clone, Default)]
pub struct ChatInput {
    pub model: String,
    pub stream: bool,
    pub system: Option<String>,
    pub messages: Vec<Message>,
    /// 请求里声明的工具名, 供后续条件匹配使用
    pub tool_names: Vec<String>,
}

/// 单条消息
#[derive(Debug, Clone, Default)]
pub struct Message {
    pub role: String,
    pub text: String,
    pub tool_calls: Vec<ToolCall>,
    pub tool_call_id: Option<String>,
}

/// 工具调用
#[derive(Debug, Clone)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

/// 统一后的对话输出
#[derive(Debug, Clone)]
pub struct ChatOutput {
    pub text: String,
    /// 思考内容, 空串表示不输出
    pub reasoning: String,
    pub tool_calls: Vec<ToolCall>,
    pub stop_kind: StopKind,
    pub prompt_tokens: usize,
    pub completion_tokens: usize,
}

impl ChatOutput {
    /// 粗略估算 token: 约 4 个字符 1 个 token
    pub fn estimate_tokens(text: &str) -> usize {
        text.chars().count().div_ceil(4)
    }
}
