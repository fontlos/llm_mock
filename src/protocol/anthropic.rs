//! Anthropic 兼容协议: 请求解析.

use serde::Deserialize;
use serde_json::Value;

use crate::protocol::ir::{ChatInput, Message, ToolCall};

/// POST /v1/messages 的请求体, 只取需要的字段.
#[derive(Debug, Clone, Deserialize)]
pub struct MessagesRequest {
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub messages: Vec<RawMessage>,
    #[serde(default)]
    pub system: Option<Value>,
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
}

impl MessagesRequest {
    /// 转成统一输入.
    pub fn into_input(self) -> ChatInput {
        let system = self
            .system
            .as_ref()
            .map(collect_blocks)
            .filter(|text| !text.is_empty());

        let messages = self
            .messages
            .into_iter()
            .map(|raw| {
                let (text, tool_calls) = match &raw.content {
                    Some(Value::Array(items)) => {
                        let text = items
                            .iter()
                            .filter(|item| item.get("type").and_then(Value::as_str) == Some("text"))
                            .filter_map(|item| item.get("text").and_then(Value::as_str))
                            .collect::<Vec<_>>()
                            .join("");
                        let calls = items
                            .iter()
                            .filter(|item| {
                                item.get("type").and_then(Value::as_str) == Some("tool_use")
                            })
                            .map(|item| ToolCall {
                                id: item
                                    .get("id")
                                    .and_then(Value::as_str)
                                    .unwrap_or("toolu_mock_in")
                                    .to_string(),
                                name: item
                                    .get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                                    .to_string(),
                                arguments: item.get("input").cloned().unwrap_or(Value::Null),
                            })
                            .collect();
                        (text, calls)
                    }
                    _ => (
                        collect_blocks(&raw.content.clone().unwrap_or(Value::Null)),
                        Vec::new(),
                    ),
                };

                let tool_call_id = match &raw.content {
                    Some(Value::Array(items)) => items.iter().find_map(|item| {
                        (item.get("type").and_then(Value::as_str) == Some("tool_result"))
                            .then(|| {
                                item.get("tool_use_id")
                                    .and_then(Value::as_str)
                                    .map(str::to_string)
                            })
                            .flatten()
                    }),
                    _ => None,
                };

                Message {
                    role: raw.role,
                    text,
                    tool_calls,
                    tool_call_id,
                }
            })
            .collect();

        let tool_names = self
            .tools
            .iter()
            .filter_map(|tool| tool.get("name").and_then(Value::as_str))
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

/// 把 content (字符串或内容块数组) 拍平成纯文本.
fn collect_blocks(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .filter_map(|item| item.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join(""),
        _ => String::new(),
    }
}
