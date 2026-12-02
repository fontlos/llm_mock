//! Anthropic 兼容协议

use salvo::http::StatusCode;
use salvo::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::AppError;
use crate::protocol::ir::{ChatInput, ChatOutput, Message, StopKind, ToolCall};
use crate::utils::split_text;

/// Mock 思考块签名, 真实 API 用它校验思考块, 这里固定占位
const MOCK_SIGNATURE: &str = "mock-signature";

/// POST /v1/messages 的请求体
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

/// 把 content 扁平化成纯文本
fn content_text(content: &Value) -> String {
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

impl MessagesRequest {
    /// 转成统一输入
    pub fn into_input(self) -> ChatInput {
        let system = self
            .system
            .as_ref()
            .map(content_text)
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
                        content_text(&raw.content.clone().unwrap_or(Value::Null)),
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

/// Anthropic 的 stop_reason
fn stop_reason(kind: StopKind) -> &'static str {
    match kind {
        StopKind::Stop => "end_turn",
        StopKind::ToolCalls => "tool_use",
        StopKind::Length => "max_tokens",
    }
}

fn sse_event(event: &str, data: &Value) -> String {
    format!("event: {event}\ndata: {data}\n\n")
}

/// 非流式响应
pub fn render(input: &ChatInput, output: &ChatOutput) -> Value {
    let mut content = Vec::new();
    if !output.reasoning.is_empty() {
        content.push(json!({
            "type": "thinking",
            "thinking": output.reasoning,
            "signature": MOCK_SIGNATURE,
        }));
    }
    if !output.text.is_empty() {
        content.push(json!({"type": "text", "text": output.text}));
    }
    for call in &output.tool_calls {
        content.push(json!({
            "type": "tool_use",
            "id": call.id,
            "name": call.name,
            "input": call.arguments,
        }));
    }
    if content.is_empty() {
        content.push(json!({"type": "text", "text": ""}));
    }

    json!({
        "id": "msg_mock_1",
        "type": "message",
        "role": "assistant",
        "model": input.model,
        "content": content,
        "stop_reason": stop_reason(output.stop_kind),
        "stop_sequence": Value::Null,
        "usage": {
            "input_tokens": output.prompt_tokens,
            "output_tokens": output.completion_tokens,
        },
    })
}

/// 流式响应
///
/// 文本按 `chunk_size` 个字符切分成多个 text delta, 每个工具调用各占一个 content block.
pub fn render_stream(input: &ChatInput, output: &ChatOutput, chunk_size: usize) -> Vec<String> {
    let mut events = Vec::new();

    events.push(sse_event(
        "message_start",
        &json!({
            "type": "message_start",
            "message": {
                "id": "msg_mock_1",
                "type": "message",
                "role": "assistant",
                "model": input.model,
                "content": [],
                "stop_reason": Value::Null,
                "stop_sequence": Value::Null,
                "usage": {"input_tokens": output.prompt_tokens, "output_tokens": 0},
            },
        }),
    ));

    let mut block_index = 0;
    if !output.reasoning.is_empty() {
        events.push(sse_event(
            "content_block_start",
            &json!({
                "type": "content_block_start",
                "index": block_index,
                "content_block": {"type": "thinking", "thinking": ""},
            }),
        ));
        for piece in split_text(&output.reasoning, chunk_size) {
            events.push(sse_event(
                "content_block_delta",
                &json!({
                    "type": "content_block_delta",
                    "index": block_index,
                    "delta": {"type": "thinking_delta", "thinking": piece},
                }),
            ));
        }
        events.push(sse_event(
            "content_block_delta",
            &json!({
                "type": "content_block_delta",
                "index": block_index,
                "delta": {"type": "signature_delta", "signature": MOCK_SIGNATURE},
            }),
        ));
        events.push(sse_event(
            "content_block_stop",
            &json!({"type": "content_block_stop", "index": block_index}),
        ));
        block_index += 1;
    }

    if !output.text.is_empty() {
        events.push(sse_event(
            "content_block_start",
            &json!({
                "type": "content_block_start",
                "index": block_index,
                "content_block": {"type": "text", "text": ""},
            }),
        ));
        for piece in split_text(&output.text, chunk_size) {
            events.push(sse_event(
                "content_block_delta",
                &json!({
                    "type": "content_block_delta",
                    "index": block_index,
                    "delta": {"type": "text_delta", "text": piece},
                }),
            ));
        }
        events.push(sse_event(
            "content_block_stop",
            &json!({"type": "content_block_stop", "index": block_index}),
        ));
        block_index += 1;
    }

    for call in &output.tool_calls {
        events.push(sse_event(
            "content_block_start",
            &json!({
                "type": "content_block_start",
                "index": block_index,
                "content_block": {
                    "type": "tool_use",
                    "id": call.id,
                    "name": call.name,
                    "input": {},
                },
            }),
        ));
        for piece in split_text(&call.arguments.to_string(), chunk_size) {
            events.push(sse_event(
                "content_block_delta",
                &json!({
                    "type": "content_block_delta",
                    "index": block_index,
                    "delta": {"type": "input_json_delta", "partial_json": piece},
                }),
            ));
        }
        events.push(sse_event(
            "content_block_stop",
            &json!({"type": "content_block_stop", "index": block_index}),
        ));
        block_index += 1;
    }

    events.push(sse_event(
        "message_delta",
        &json!({
            "type": "message_delta",
            "delta": {"stop_reason": stop_reason(output.stop_kind), "stop_sequence": Value::Null},
            "usage": {"output_tokens": output.completion_tokens},
        }),
    ));
    events.push(sse_event("message_stop", &json!({"type": "message_stop"})));
    events
}

/// Anthropic 协议的错误响应
fn error_type(err: &AppError) -> &'static str {
    match err {
        AppError::BadRequest(_) => "invalid_request_error",
        AppError::NotFound(_) => "not_found_error",
        AppError::Payload(_) => "request_too_large",
        AppError::Db(_) => "api_error",
        AppError::Injected(status, _) => match status {
            400 => "invalid_request_error",
            401 => "authentication_error",
            403 => "permission_error",
            404 => "not_found_error",
            413 => "request_too_large",
            429 => "rate_limit_error",
            529 => "overloaded_error",
            500..=599 => "api_error",
            _ => "invalid_request_error",
        },
    }
}

pub fn render_error(res: &mut Response, err: &AppError) {
    let status = StatusCode::from_u16(err.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let error_type = error_type(err);
    let error = json!({
        "type": "error",
        "error": {"type": error_type, "message": err.message()},
    });
    res.status_code(status);
    res.render(Json(error));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::ir::{StopKind, ToolCall};

    fn event_data(event: &str) -> Value {
        let data = event
            .lines()
            .find_map(|line| line.strip_prefix("data: "))
            .unwrap();
        serde_json::from_str(data).unwrap()
    }

    #[test]
    fn tool_use_input_streams_incrementally() {
        let call = ToolCall {
            id: "call_mock_0".to_string(),
            name: "search".to_string(),
            arguments: json!({"query": "rust mock", "top_k": 3}),
        };
        let arguments = call.arguments.to_string();
        let output = ChatOutput {
            text: String::new(),
            reasoning: String::new(),
            tool_calls: vec![call],
            stop_kind: StopKind::ToolCalls,
            prompt_tokens: 3,
            completion_tokens: 5,
        };
        let input = ChatInput {
            model: "claude-test".to_string(),
            ..Default::default()
        };

        let events = render_stream(&input, &output, 3);
        let mut joined = String::new();
        let mut starts = 0;
        let mut deltas = 0;
        for event in &events {
            let value = event_data(event);
            match value["type"].as_str().unwrap_or_default() {
                "content_block_start" => {
                    assert_eq!(value["content_block"]["type"], "tool_use");
                    assert_eq!(value["content_block"]["id"], "call_mock_0");
                    assert_eq!(value["content_block"]["name"], "search");
                    starts += 1;
                }
                "content_block_delta" => {
                    let piece = value["delta"]["partial_json"].as_str().unwrap();
                    assert!(piece.chars().count() <= 3);
                    joined.push_str(piece);
                    deltas += 1;
                }
                _ => {}
            }
        }

        assert_eq!(starts, 1);
        assert!(deltas > 1);
        assert_eq!(joined, arguments);
    }

    #[test]
    fn thinking_precedes_text() {
        let output = ChatOutput {
            text: "answer".to_string(),
            reasoning: "think".to_string(),
            tool_calls: Vec::new(),
            stop_kind: StopKind::Stop,
            prompt_tokens: 2,
            completion_tokens: 3,
        };
        let input = ChatInput {
            model: "claude-test".to_string(),
            ..Default::default()
        };

        let rendered = render(&input, &output);
        assert_eq!(rendered["content"][0]["type"], "thinking");
        assert_eq!(rendered["content"][0]["thinking"], "think");
        assert_eq!(rendered["content"][0]["signature"], MOCK_SIGNATURE);
        assert_eq!(rendered["content"][1]["type"], "text");
        assert_eq!(rendered["content"][1]["text"], "answer");

        let events = render_stream(&input, &output, 2);
        let mut thinking = String::new();
        let mut text = String::new();
        let mut signature_seen = false;
        let mut text_started = false;
        let mut thinking_start_index = None;
        let mut text_start_index = None;
        for event in &events {
            let value = event_data(event);
            match value["type"].as_str().unwrap_or_default() {
                "content_block_start" => match value["content_block"]["type"].as_str() {
                    Some("thinking") => thinking_start_index = value["index"].as_i64(),
                    Some("text") => text_start_index = value["index"].as_i64(),
                    _ => {}
                },
                "content_block_delta" => match value["delta"]["type"].as_str() {
                    Some("thinking_delta") => {
                        assert!(!text_started);
                        thinking.push_str(value["delta"]["thinking"].as_str().unwrap());
                    }
                    Some("signature_delta") => {
                        assert_eq!(value["delta"]["signature"], MOCK_SIGNATURE);
                        signature_seen = true;
                    }
                    Some("text_delta") => {
                        assert!(signature_seen);
                        text_started = true;
                        text.push_str(value["delta"]["text"].as_str().unwrap());
                    }
                    _ => {}
                },
                _ => {}
            }
        }

        assert_eq!(thinking_start_index, Some(0));
        assert_eq!(text_start_index, Some(1));
        assert!(signature_seen);
        assert_eq!(thinking, "think");
        assert_eq!(text, "answer");
    }

    #[test]
    fn thinking_precedes_tool_use() {
        let call = ToolCall {
            id: "call_mock_0".to_string(),
            name: "search".to_string(),
            arguments: json!({"query": "rust mock"}),
        };
        let output = ChatOutput {
            text: String::new(),
            reasoning: "think".to_string(),
            tool_calls: vec![call],
            stop_kind: StopKind::ToolCalls,
            prompt_tokens: 1,
            completion_tokens: 2,
        };
        let input = ChatInput {
            model: "claude-test".to_string(),
            ..Default::default()
        };

        let rendered = render(&input, &output);
        assert_eq!(rendered["content"].as_array().unwrap().len(), 2);
        assert_eq!(rendered["content"][0]["type"], "thinking");
        assert_eq!(rendered["content"][1]["type"], "tool_use");

        let events = render_stream(&input, &output, 2);
        let mut starts = Vec::new();
        let mut thinking_seen = false;
        let mut tool_delta_seen = false;
        for event in &events {
            let value = event_data(event);
            match value["type"].as_str().unwrap_or_default() {
                "content_block_start" => {
                    starts.push((
                        value["content_block"]["type"].as_str().unwrap().to_string(),
                        value["index"].as_i64().unwrap(),
                    ));
                }
                "content_block_delta" => match value["delta"]["type"].as_str() {
                    Some("thinking_delta") => thinking_seen = true,
                    Some("input_json_delta") => {
                        assert!(thinking_seen);
                        tool_delta_seen = true;
                    }
                    _ => {}
                },
                _ => {}
            }
        }

        assert_eq!(
            starts,
            vec![("thinking".to_string(), 0), ("tool_use".to_string(), 1)]
        );
        assert!(tool_delta_seen);
    }

    #[test]
    fn empty_reasoning_is_omitted() {
        let output = ChatOutput {
            text: "answer".to_string(),
            reasoning: String::new(),
            tool_calls: Vec::new(),
            stop_kind: StopKind::Stop,
            prompt_tokens: 1,
            completion_tokens: 1,
        };
        let input = ChatInput {
            model: "claude-test".to_string(),
            ..Default::default()
        };

        let rendered = render(&input, &output);
        assert_eq!(rendered["content"][0]["type"], "text");
        for event in render_stream(&input, &output, 2) {
            let value = event_data(&event);
            assert_ne!(value["content_block"]["type"], "thinking");
            assert_ne!(value["delta"]["type"], "thinking_delta");
            assert_ne!(value["delta"]["type"], "signature_delta");
        }
    }

    #[test]
    fn injected_statuses_map_to_error_types() {
        assert_eq!(
            error_type(&AppError::injected(413, "")),
            "request_too_large"
        );
        assert_eq!(error_type(&AppError::injected(529, "")), "overloaded_error");
        assert_eq!(error_type(&AppError::injected(429, "")), "rate_limit_error");
        assert_eq!(error_type(&AppError::injected(503, "")), "api_error");
    }
}
