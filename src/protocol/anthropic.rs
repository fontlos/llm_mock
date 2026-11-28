//! Anthropic 兼容协议: 请求解析与响应渲染.

use salvo::http::StatusCode;
use salvo::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::AppError;
use crate::protocol::ir::{ChatInput, ChatOutput, Message, StopKind, ToolCall};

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

/// Anthropic 的 stop_reason.
fn stop_reason(kind: StopKind) -> &'static str {
    match kind {
        StopKind::Stop => "end_turn",
        StopKind::ToolCalls => "tool_use",
        StopKind::Length => "max_tokens",
    }
}

fn sse_named(event: &str, data: &Value) -> String {
    format!("event: {event}\ndata: {data}\n\n")
}

/// 非流式响应.
pub fn render(input: &ChatInput, output: &ChatOutput) -> Value {
    let mut content = Vec::new();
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

/// 流式响应. 阶段一只发单块内容, 分片留到阶段二.
pub fn render_stream(input: &ChatInput, output: &ChatOutput) -> String {
    let mut body = String::new();

    body.push_str(&sse_named(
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
    if !output.text.is_empty() {
        body.push_str(&sse_named(
            "content_block_start",
            &json!({
                "type": "content_block_start",
                "index": block_index,
                "content_block": {"type": "text", "text": ""},
            }),
        ));
        body.push_str(&sse_named(
            "content_block_delta",
            &json!({
                "type": "content_block_delta",
                "index": block_index,
                "delta": {"type": "text_delta", "text": output.text},
            }),
        ));
        body.push_str(&sse_named(
            "content_block_stop",
            &json!({"type": "content_block_stop", "index": block_index}),
        ));
        block_index += 1;
    }

    for call in &output.tool_calls {
        body.push_str(&sse_named(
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
        body.push_str(&sse_named(
            "content_block_delta",
            &json!({
                "type": "content_block_delta",
                "index": block_index,
                "delta": {"type": "input_json_delta", "partial_json": call.arguments.to_string()},
            }),
        ));
        body.push_str(&sse_named(
            "content_block_stop",
            &json!({"type": "content_block_stop", "index": block_index}),
        ));
        block_index += 1;
    }

    body.push_str(&sse_named(
        "message_delta",
        &json!({
            "type": "message_delta",
            "delta": {"stop_reason": stop_reason(output.stop_kind), "stop_sequence": Value::Null},
            "usage": {"output_tokens": output.completion_tokens},
        }),
    ));
    body.push_str(&sse_named("message_stop", &json!({"type": "message_stop"})));
    body
}

/// 错误类型字符串
fn error_type(err: &AppError) -> &'static str {
    match err {
        AppError::BadRequest(_) => "invalid_request_error",
        AppError::NotFound(_) => "not_found_error",
        AppError::Db(_) => "api_error",
    }
}

/// Anthropic 形状的错误体
pub(crate) fn error_body(err: &AppError) -> Value {
    json!({
        "type": "error",
        "error": {"type": error_type(err), "message": err.message()},
    })
}

/// 按 Anthropic 协议写错误响应
pub fn render_error(res: &mut Response, err: &AppError) {
    let status = StatusCode::from_u16(err.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    res.status_code(status);
    res.render(Json(error_body(err)));
}
