//! OpenAI 兼容协议: 请求解析.

use serde::Deserialize;
use serde_json::Value;

use crate::protocol::ir::{ChatInput, Message, ToolCall};

/// POST /v1/chat/completions 的请求体, 只取需要的字段.
#[derive(Debug, Clone, Deserialize)]
pub struct ChatRequest {
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub messages: Vec<RawMessage>,
    #[serde(default)]
    pub stream: bool,
    #[serde(default)]
    pub tools: Vec<Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawMessage {
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub content: Option<Value>,
    #[serde(default)]
    pub tool_calls: Vec<RawToolCall>,
    #[serde(default)]
    pub tool_call_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawToolCall {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub function: Option<RawFunction>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawFunction {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub arguments: String,
}

impl ChatRequest {
    /// 转成统一输入.
    pub fn into_input(self) -> ChatInput {
        let mut system = None;
        let mut messages = Vec::new();

        for raw in self.messages {
            let text = content_text(&raw.content);
            match raw.role.as_str() {
                "system" | "developer" => {
                    if !text.is_empty() {
                        system = Some(match system {
                            Some(prev) => format!("{prev}\n{text}"),
                            None => text,
                        });
                    }
                }
                _ => messages.push(Message {
                    role: raw.role,
                    text,
                    tool_calls: raw
                        .tool_calls
                        .iter()
                        .map(|call| ToolCall {
                            id: if call.id.is_empty() {
                                "call_mock_in".to_string()
                            } else {
                                call.id.clone()
                            },
                            name: call
                                .function
                                .as_ref()
                                .map(|fun| fun.name.clone())
                                .unwrap_or_default(),
                            arguments: call
                                .function
                                .as_ref()
                                .and_then(|fun| serde_json::from_str(&fun.arguments).ok())
                                .unwrap_or(Value::Null),
                        })
                        .collect(),
                    tool_call_id: raw.tool_call_id,
                }),
            }
        }

        let tool_names = self
            .tools
            .iter()
            .filter_map(|tool| tool.pointer("/function/name").and_then(Value::as_str))
            .map(str::to_string)
            .collect();

        ChatInput {
            model: self.model,
            stream: self.stream,
            system,
            messages,
            tool_names,
        }
    }
}

/// content 既可能是字符串, 也可能是内容块数组.
pub fn content_text(content: &Option<Value>) -> String {
    match content {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| item.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join(""),
        _ => String::new(),
    }
}
