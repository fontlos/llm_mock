//! 统一中间表示, 屏蔽 OpenAI / Anthropic 的差异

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

impl Message {
    /// 工具结果消息: OpenAI 用 role=tool, Anthropic 的 tool_result 块在 user 消息里
    pub fn is_tool_result(&self) -> bool {
        self.role == "tool" || self.tool_call_id.is_some()
    }

    /// 真正的 user 文本消息, 不包含工具结果
    pub fn is_user_text(&self) -> bool {
        self.role == "user" && self.tool_call_id.is_none() && self.tool_calls.is_empty()
    }
}

impl ChatInput {
    /// 第一条真正的 user 消息文本, 用于链头匹配
    pub fn head_user_text(&self) -> Option<&str> {
        self.messages
            .iter()
            .find(|message| message.is_user_text())
            .map(|message| message.text.as_str())
    }

    /// 最后一条真正的 user 消息文本, 用于模板变量
    // TODO: 模板变量提交后开始使用, 届时移除 allow. 替换条件: 阶段五模板变量落地.
    #[allow(dead_code)]
    pub fn last_user_text(&self) -> Option<&str> {
        self.messages
            .iter()
            .rev()
            .find(|message| message.is_user_text())
            .map(|message| message.text.as_str())
    }

    /// 已完成的工具轮次: 每个 assistant 工具调用消息后面出现工具结果算一轮
    pub fn completed_tool_rounds(&self) -> usize {
        self.messages
            .iter()
            .enumerate()
            .filter(|(index, message)| {
                if message.tool_calls.is_empty() {
                    return false;
                }
                self.messages[index + 1..]
                    .iter()
                    .filter(|result| result.is_tool_result())
                    .any(|result| match result.tool_call_id.as_deref() {
                        Some(id) => message.tool_calls.iter().any(|call| call.id.as_str() == id),
                        // 部分框架不返回 tool_call_id, 此时退化为按顺序匹配
                        None => true,
                    })
            })
            .count()
    }

    /// 上一步执行的工具名, 通过工具结果回溯对应的工具调用
    pub fn last_tool_name(&self) -> Option<&str> {
        for (index, message) in self.messages.iter().enumerate().rev() {
            if !message.is_tool_result() {
                continue;
            }
            let mut previous_calls = self.messages[..index]
                .iter()
                .rev()
                .flat_map(|item| item.tool_calls.iter().rev());
            if let Some(id) = message.tool_call_id.as_deref() {
                if let Some(call) = previous_calls.find(|call| call.id.as_str() == id) {
                    return Some(call.name.as_str());
                }
            } else if let Some(call) = previous_calls.next() {
                return Some(call.name.as_str());
            }
        }
        None
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text_message(role: &str, text: &str) -> Message {
        Message {
            role: role.to_string(),
            text: text.to_string(),
            ..Message::default()
        }
    }

    fn tool_call(id: &str, name: &str) -> ToolCall {
        ToolCall {
            id: id.to_string(),
            name: name.to_string(),
            arguments: json!({}),
        }
    }

    #[test]
    fn head_and_last_user_skip_tool_results() {
        let input = ChatInput {
            model: "m".to_string(),
            messages: vec![
                text_message("user", "链头"),
                text_message("assistant", ""),
                Message {
                    role: "tool".to_string(),
                    text: "结果".to_string(),
                    tool_call_id: Some("call_1".to_string()),
                    ..Message::default()
                },
                text_message("user", "后续"),
            ],
            ..ChatInput::default()
        };
        assert_eq!(input.head_user_text(), Some("链头"));
        assert_eq!(input.last_user_text(), Some("后续"));
    }

    #[test]
    fn anthropic_tool_result_is_not_user_text() {
        let input = ChatInput {
            messages: vec![Message {
                role: "user".to_string(),
                text: String::new(),
                tool_calls: Vec::new(),
                tool_call_id: Some("toolu_1".to_string()),
            }],
            ..ChatInput::default()
        };
        assert_eq!(input.head_user_text(), None);
    }

    #[test]
    fn counts_completed_tool_rounds() {
        let input = ChatInput {
            messages: vec![
                text_message("user", "开始"),
                Message {
                    role: "assistant".to_string(),
                    tool_calls: vec![tool_call("call_1", "first")],
                    ..Message::default()
                },
                Message {
                    role: "tool".to_string(),
                    tool_call_id: Some("call_1".to_string()),
                    ..Message::default()
                },
                Message {
                    role: "assistant".to_string(),
                    tool_calls: vec![tool_call("call_2", "second")],
                    ..Message::default()
                },
                Message {
                    role: "tool".to_string(),
                    tool_call_id: Some("call_2".to_string()),
                    ..Message::default()
                },
                Message {
                    role: "assistant".to_string(),
                    tool_calls: vec![tool_call("call_3", "pending")],
                    ..Message::default()
                },
            ],
            ..ChatInput::default()
        };
        assert_eq!(input.completed_tool_rounds(), 2);
        assert_eq!(input.last_tool_name(), Some("second"));
    }

    #[test]
    fn last_tool_name_uses_result_id() {
        let input = ChatInput {
            messages: vec![
                Message {
                    role: "assistant".to_string(),
                    tool_calls: vec![tool_call("call_a", "alpha"), tool_call("call_b", "beta")],
                    ..Message::default()
                },
                Message {
                    role: "tool".to_string(),
                    tool_call_id: Some("call_a".to_string()),
                    ..Message::default()
                },
            ],
            ..ChatInput::default()
        };
        assert_eq!(input.last_tool_name(), Some("alpha"));
    }
}
