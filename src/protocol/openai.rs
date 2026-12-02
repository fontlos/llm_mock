//! OpenAI 兼容协议

use salvo::http::StatusCode;
use salvo::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::AppError;
use crate::protocol::ir::{ChatInput, ChatOutput, Message, StopKind, ToolCall};
use crate::utils;

/// POST /v1/chat/completions 的请求体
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

/// 把 content 扁平化成纯文本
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

impl ChatRequest {
    /// 转成统一输入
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

/// OpenAI 的 stop_reason.
fn stop_reason(kind: StopKind) -> &'static str {
    match kind {
        StopKind::Stop => "stop",
        StopKind::ToolCalls => "tool_calls",
        StopKind::Length => "length",
    }
}

fn message_id(prompt_tokens: usize, completion_tokens: usize) -> String {
    format!("chatcmpl-mock-{}", prompt_tokens + completion_tokens)
}

fn tool_calls_value(output: &ChatOutput) -> Value {
    if output.tool_calls.is_empty() {
        return Value::Null;
    }
    Value::Array(
        output
            .tool_calls
            .iter()
            .map(|call| {
                json!({
                    "id": call.id,
                    "type": "function",
                    "function": {
                        "name": call.name,
                        "arguments": call.arguments.to_string(),
                    },
                })
            })
            .collect(),
    )
}

fn sse_event(data: &Value) -> String {
    format!("data: {data}\n\n")
}

/// 非流式响应
pub fn render(input: &ChatInput, output: &ChatOutput) -> Value {
    let content = if output.text.is_empty() {
        Value::Null
    } else {
        Value::String(output.text.clone())
    };

    let mut message = json!({
        "role": "assistant",
        "content": content,
        "tool_calls": tool_calls_value(output),
    });
    if !output.reasoning.is_empty() {
        message["reasoning_content"] = Value::String(output.reasoning.clone());
    }

    json!({
        "id": message_id(output.prompt_tokens, output.completion_tokens),
        "object": "chat.completion",
        "created": utils::timestamp(),
        "model": input.model,
        "choices": [{
            "index": 0,
            "message": message,
            "finish_reason": stop_reason(output.stop_kind),
        }],
        "usage": {
            "prompt_tokens": output.prompt_tokens,
            "completion_tokens": output.completion_tokens,
            "total_tokens": output.prompt_tokens + output.completion_tokens,
        },
    })
}

/// 流式响应
///
/// 文本按 `chunk_size` 个字符切分成多个 chunk, 每个工具调用各占一个 chunk.
pub fn render_stream(input: &ChatInput, output: &ChatOutput, chunk_size: usize) -> Vec<String> {
    let id = message_id(output.prompt_tokens, output.completion_tokens);
    let created = utils::timestamp();
    let mut events = Vec::new();

    events.push(sse_event(&json!({
        "id": id,
        "object": "chat.completion.chunk",
        "created": created,
        "model": input.model,
        "choices": [{"index": 0, "delta": {"role": "assistant", "content": ""}, "finish_reason": null}],
    })));

    for piece in utils::split_text(&output.reasoning, chunk_size) {
        events.push(sse_event(&json!({
            "id": id,
            "object": "chat.completion.chunk",
            "created": created,
            "model": input.model,
            "choices": [{"index": 0, "delta": {"reasoning_content": piece}, "finish_reason": null}],
        })));
    }

    for piece in utils::split_text(&output.text, chunk_size) {
        events.push(sse_event(&json!({
            "id": id,
            "object": "chat.completion.chunk",
            "created": created,
            "model": input.model,
            "choices": [{"index": 0, "delta": {"content": piece}, "finish_reason": null}],
        })));
    }

    for (index, call) in output.tool_calls.iter().enumerate() {
        // 首条 delta 只带 id / name, 参数从下一块开始增量输出
        events.push(sse_event(&json!({
            "id": id,
            "object": "chat.completion.chunk",
            "created": created,
            "model": input.model,
            "choices": [{
                "index": 0,
                "delta": {
                    "tool_calls": [{
                        "index": index,
                        "id": call.id,
                        "type": "function",
                        "function": {"name": call.name, "arguments": ""},
                    }]
                },
                "finish_reason": null,
            }],
        })));
        for piece in utils::split_text(&call.arguments.to_string(), chunk_size) {
            events.push(sse_event(&json!({
                "id": id,
                "object": "chat.completion.chunk",
                "created": created,
                "model": input.model,
                "choices": [{
                    "index": 0,
                    "delta": {"tool_calls": [{"index": index, "function": {"arguments": piece}}]},
                    "finish_reason": null,
                }],
            })));
        }
    }

    events.push(sse_event(&json!({
        "id": id,
        "object": "chat.completion.chunk",
        "created": created,
        "model": input.model,
        "choices": [{"index": 0, "delta": {}, "finish_reason": stop_reason(output.stop_kind)}],
        "usage": {
            "prompt_tokens": output.prompt_tokens,
            "completion_tokens": output.completion_tokens,
            "total_tokens": output.prompt_tokens + output.completion_tokens,
        },
    })));
    events.push("data: [DONE]\n\n".to_string());
    events
}

/// OpenAI 协议的错误响应
fn error_type(err: &AppError) -> &'static str {
    match err {
        AppError::BadRequest(_) | AppError::Payload(_) => "invalid_request_error",
        AppError::NotFound(_) => "not_found_error",
        AppError::Db(_) => "server_error",
        AppError::Injected(status, _) => match status {
            400 | 413 | 422 => "invalid_request_error",
            401 => "authentication_error",
            403 => "permission_error",
            404 => "not_found_error",
            429 => "rate_limit_error",
            500..=599 => "server_error",
            _ => "invalid_request_error",
        },
    }
}

pub fn render_error(res: &mut Response, err: &AppError) {
    let status = StatusCode::from_u16(err.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let error_type = error_type(err);
    let error = json!({
        "error": {
            "message": err.message(),
            "type": error_type,
            "param": null,
            "code": null,
        }
    });
    res.status_code(status);
    res.render(Json(error));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk_event_data(event: &str) -> Option<Value> {
        let line = event.trim();
        let data = line.strip_prefix("data: ")?;
        if data == "[DONE]" {
            return None;
        }
        serde_json::from_str(data).ok()
    }

    #[test]
    fn tool_call_arguments_stream_incrementally() {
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
            prompt_tokens: 2,
            completion_tokens: 4,
        };
        let input = ChatInput {
            model: "test-model".to_string(),
            ..Default::default()
        };

        let events = render_stream(&input, &output, 4);
        let mut joined = String::new();
        let mut first_delta_seen = false;
        let mut argument_chunks = 0;
        for event in &events {
            let Some(value) = chunk_event_data(event) else {
                continue;
            };
            let Some(calls) = value["choices"][0]["delta"]["tool_calls"].as_array() else {
                continue;
            };
            let tool_call = &calls[0];
            if !first_delta_seen {
                assert_eq!(tool_call["index"], 0);
                assert_eq!(tool_call["id"], "call_mock_0");
                assert_eq!(tool_call["function"]["name"], "search");
                assert_eq!(tool_call["function"]["arguments"], "");
                first_delta_seen = true;
                continue;
            }
            let piece = tool_call["function"]["arguments"].as_str().unwrap();
            assert!(piece.chars().count() <= 4);
            joined.push_str(piece);
            argument_chunks += 1;
        }

        assert!(first_delta_seen);
        assert!(argument_chunks > 1);
        assert_eq!(joined, arguments);
    }

    #[test]
    fn reasoning_precedes_content() {
        let output = ChatOutput {
            text: "answer".to_string(),
            reasoning: "think".to_string(),
            tool_calls: Vec::new(),
            stop_kind: StopKind::Stop,
            prompt_tokens: 1,
            completion_tokens: 2,
        };
        let input = ChatInput {
            model: "test-model".to_string(),
            ..Default::default()
        };

        let rendered = render(&input, &output);
        assert_eq!(
            rendered["choices"][0]["message"]["reasoning_content"],
            "think"
        );
        assert_eq!(rendered["choices"][0]["message"]["content"], "answer");

        let events = render_stream(&input, &output, 2);
        let mut reasoning_chunks = 0;
        let mut content_chunks = 0;
        let mut seen_content = false;
        for event in &events {
            let Some(value) = chunk_event_data(event) else {
                continue;
            };
            let delta = &value["choices"][0]["delta"];
            if let Some(piece) = delta["reasoning_content"].as_str() {
                assert!(!seen_content, "reasoning chunk after content");
                assert!(!piece.is_empty());
                reasoning_chunks += 1;
            }
            if let Some(piece) = delta["content"].as_str()
                && !piece.is_empty()
            {
                seen_content = true;
                content_chunks += 1;
            }
        }

        assert!(reasoning_chunks > 1);
        assert!(content_chunks > 1);
    }

    #[test]
    fn reasoning_precedes_tool_calls() {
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
            model: "test-model".to_string(),
            ..Default::default()
        };

        let rendered = render(&input, &output);
        assert_eq!(
            rendered["choices"][0]["message"]["reasoning_content"],
            "think"
        );
        assert_eq!(
            rendered["choices"][0]["message"]["tool_calls"]
                .as_array()
                .unwrap()
                .len(),
            1
        );

        let events = render_stream(&input, &output, 2);
        let mut reasoning_chunks = 0;
        let mut tool_seen = false;
        for event in &events {
            let Some(value) = chunk_event_data(event) else {
                continue;
            };
            let delta = &value["choices"][0]["delta"];
            if delta.get("reasoning_content").is_some() {
                assert!(!tool_seen, "reasoning chunk after tool call");
                reasoning_chunks += 1;
            }
            if let Some(calls) = delta["tool_calls"].as_array() {
                assert!(reasoning_chunks > 0);
                assert_eq!(calls[0]["index"], 0);
                tool_seen = true;
            }
        }

        assert!(reasoning_chunks > 1);
        assert!(tool_seen);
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
            model: "test-model".to_string(),
            ..Default::default()
        };

        let rendered = render(&input, &output);
        assert!(
            rendered["choices"][0]["message"]
                .get("reasoning_content")
                .is_none()
        );
        for event in render_stream(&input, &output, 2) {
            let Some(value) = chunk_event_data(&event) else {
                continue;
            };
            assert!(
                value["choices"][0]["delta"]
                    .get("reasoning_content")
                    .is_none()
            );
        }
    }

    #[test]
    fn injected_statuses_map_to_error_types() {
        assert_eq!(
            error_type(&AppError::injected(401, "")),
            "authentication_error"
        );
        assert_eq!(error_type(&AppError::injected(429, "")), "rate_limit_error");
        assert_eq!(error_type(&AppError::injected(503, "")), "server_error");
        assert_eq!(
            error_type(&AppError::injected(418, "")),
            "invalid_request_error"
        );
    }
}
