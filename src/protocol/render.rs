//! 由统一输出渲染各协议响应体.

use serde_json::{Value, json};

use crate::db::now_secs;
use crate::protocol::ir::{ChatInput, ChatOutput, StopKind};

/// OpenAI 的 finish_reason.
pub fn openai_finish_reason(kind: StopKind) -> &'static str {
    match kind {
        StopKind::Stop => "stop",
        StopKind::ToolCalls => "tool_calls",
        StopKind::Length => "length",
    }
}

/// Anthropic 的 stop_reason.
pub fn anthropic_stop_reason(kind: StopKind) -> &'static str {
    match kind {
        StopKind::Stop => "end_turn",
        StopKind::ToolCalls => "tool_use",
        StopKind::Length => "max_tokens",
    }
}

fn message_id(prompt_tokens: usize, completion_tokens: usize) -> String {
    format!("chatcmpl-mock-{}", prompt_tokens + completion_tokens)
}

fn openai_tool_calls(output: &ChatOutput) -> Value {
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

/// OpenAI 非流式响应.
pub fn openai_response(input: &ChatInput, output: &ChatOutput) -> Value {
    let content = if output.text.is_empty() {
        Value::Null
    } else {
        Value::String(output.text.clone())
    };

    json!({
        "id": message_id(output.prompt_tokens, output.completion_tokens),
        "object": "chat.completion",
        "created": now_secs(),
        "model": input.model,
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": content,
                "tool_calls": openai_tool_calls(output),
            },
            "finish_reason": openai_finish_reason(output.stop_kind),
        }],
        "usage": {
            "prompt_tokens": output.prompt_tokens,
            "completion_tokens": output.completion_tokens,
            "total_tokens": output.prompt_tokens + output.completion_tokens,
        },
    })
}

fn sse_event(data: &Value) -> String {
    format!("data: {data}\n\n")
}

/// OpenAI 流式响应. 阶段一只发单块内容, 分片留到阶段二.
pub fn openai_stream(input: &ChatInput, output: &ChatOutput) -> String {
    let id = message_id(output.prompt_tokens, output.completion_tokens);
    let created = now_secs();
    let mut body = String::new();

    let head = json!({
        "id": id,
        "object": "chat.completion.chunk",
        "created": created,
        "model": input.model,
        "choices": [{"index": 0, "delta": {"role": "assistant", "content": ""}, "finish_reason": null}],
    });
    body.push_str(&sse_event(&head));

    if !output.text.is_empty() {
        let chunk = json!({
            "id": id,
            "object": "chat.completion.chunk",
            "created": created,
            "model": input.model,
            "choices": [{"index": 0, "delta": {"content": output.text}, "finish_reason": null}],
        });
        body.push_str(&sse_event(&chunk));
    }

    for (index, call) in output.tool_calls.iter().enumerate() {
        let chunk = json!({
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
                        "function": {"name": call.name, "arguments": call.arguments.to_string()},
                    }]
                },
                "finish_reason": null,
            }],
        });
        body.push_str(&sse_event(&chunk));
    }

    let tail = json!({
        "id": id,
        "object": "chat.completion.chunk",
        "created": created,
        "model": input.model,
        "choices": [{"index": 0, "delta": {}, "finish_reason": openai_finish_reason(output.stop_kind)}],
        "usage": {
            "prompt_tokens": output.prompt_tokens,
            "completion_tokens": output.completion_tokens,
            "total_tokens": output.prompt_tokens + output.completion_tokens,
        },
    });
    body.push_str(&sse_event(&tail));
    body.push_str("data: [DONE]\n\n");
    body
}

/// Anthropic 非流式响应.
pub fn anthropic_response(input: &ChatInput, output: &ChatOutput) -> Value {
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
        "stop_reason": anthropic_stop_reason(output.stop_kind),
        "stop_sequence": Value::Null,
        "usage": {
            "input_tokens": output.prompt_tokens,
            "output_tokens": output.completion_tokens,
        },
    })
}

fn sse_named(event: &str, data: &Value) -> String {
    format!("event: {event}\ndata: {data}\n\n")
}

/// Anthropic 流式响应. 阶段一只发单块内容, 分片留到阶段二.
pub fn anthropic_stream(input: &ChatInput, output: &ChatOutput) -> String {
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
            "delta": {"stop_reason": anthropic_stop_reason(output.stop_kind), "stop_sequence": Value::Null},
            "usage": {"output_tokens": output.completion_tokens},
        }),
    ));
    body.push_str(&sse_named("message_stop", &json!({"type": "message_stop"})));
    body
}
