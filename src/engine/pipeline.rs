//! 为请求匹配规则构造响应

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::db::models::Rule;
use crate::db::{Db, rules};
use crate::engine::matching::rule_matches;
use crate::engine::template;
use crate::error::{AppError, Result};
use crate::protocol::ir::{ChatInput, ChatOutput, Protocol, StopKind, ToolCall};
use crate::utils;

/// 选出第一条满足条件的启用规则, 无命中返回 None.
pub async fn pick_rule(
    db: &Db,
    protocol: Protocol,
    input: &ChatInput,
    headers: &[(String, String)],
) -> Result<Option<Rule>> {
    let enabled_rules = rules::list_enabled(db).await?;
    Ok(enabled_rules
        .into_iter()
        .find(|rule| rule_matches(rule, protocol, input, headers)))
}

static SEQ: OnceLock<AtomicU64> = OnceLock::new();

fn next_tool_call_seq() -> u64 {
    let seed = utils::timestamp() as u64;
    SEQ.get_or_init(|| AtomicU64::new(seed))
        .fetch_add(1, Ordering::Relaxed)
}

/// 命中规则后按配置延迟, 流式与非流式一致
pub async fn apply_delay(rule: &Rule) {
    let millis = u64::try_from(rule.delay_ms).unwrap_or(0);
    if millis > 0 {
        tokio::time::sleep(std::time::Duration::from_millis(millis)).await;
    }
}

/// 规则配置了错误注入时构造错误, 否则返回 None
pub fn injected_error(rule: &Rule) -> Option<AppError> {
    if rule.error_status == 0 {
        return None;
    }
    let status = u16::try_from(rule.error_status).unwrap_or(500);
    let message = if rule.error_message.trim().is_empty() {
        format!("[llm-mock] 规则 {} 注入错误", rule.name)
    } else {
        rule.error_message.clone()
    };
    Some(AppError::injected(status, message))
}

/// 把规则转成统一输出. 无命中时给一条可识别的默认回复.
pub fn rule_to_output(rule: Option<&Rule>, input: &ChatInput) -> ChatOutput {
    let prompt_tokens = prompt_len(input);

    match rule {
        Some(rule) => {
            let seq = next_tool_call_seq();
            let tool_calls = rule
                .tool_calls
                .iter()
                .enumerate()
                .map(|(index, spec)| ToolCall {
                    // 序号做种子加自增, 同一秒内的多轮也不会重复; 固定 id 会被框架当成重复事件
                    id: format!("call_mock_{seq}_{index}"),
                    name: spec.name.clone(),
                    arguments: template::render_json(&normalize_arguments(&spec.arguments), input),
                })
                .collect::<Vec<_>>();
            let stop_kind = StopKind::parse(&rule.stop_kind);
            let text = template::render(&rule.response_text, input);
            let reasoning = template::render(&rule.reasoning_text, input);
            let completion_tokens =
                ChatOutput::estimate_tokens(&text) + ChatOutput::estimate_tokens(&reasoning);
            ChatOutput {
                text,
                reasoning,
                completion_tokens,
                tool_calls,
                stop_kind,
                prompt_tokens,
            }
        }
        None => {
            let text = format!(
                "[llm-mock] 未命中任何规则 (model={}, messages={}, turn={}, step={})",
                input.model,
                input.messages.len(),
                input
                    .current_turn_index()
                    .map_or_else(|| "-".to_string(), |turn| turn.to_string()),
                input.step_index()
            );
            ChatOutput {
                completion_tokens: ChatOutput::estimate_tokens(&text),
                text,
                reasoning: String::new(),
                tool_calls: Vec::new(),
                stop_kind: StopKind::Stop,
                prompt_tokens,
            }
        }
    }
}

/// 工具参数尽量保证是 JSON 对象.
fn normalize_arguments(value: &serde_json::Value) -> serde_json::Value {
    if value.is_object() || value.is_array() {
        value.clone()
    } else if value.is_null() {
        serde_json::json!({})
    } else {
        serde_json::json!({ "value": value })
    }
}

fn prompt_len(input: &ChatInput) -> usize {
    let system = input.system.as_deref().unwrap_or("");
    let body: usize = input
        .messages
        .iter()
        .map(|message| message.text.len())
        .sum();
    ChatOutput::estimate_tokens(system) + body.div_ceil(4)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::models::ToolCallSpec;
    use crate::protocol::ir::Message;
    use serde_json::json;

    fn base_rule() -> Rule {
        Rule {
            id: 1,
            name: "r".to_string(),
            enabled: true,
            priority: 0,
            protocol: "any".to_string(),
            model_pattern: "*".to_string(),
            last_user_contains: String::new(),
            head_user_contains: String::new(),
            turn_index: -1,
            step_index: -1,
            last_tool_name: String::new(),
            message_count_min: 0,
            message_count_max: -1,
            headers_contains: "{}".to_string(),
            response_text: String::new(),
            reasoning_text: String::new(),
            tool_calls: Vec::new(),
            stop_kind: "stop".to_string(),
            delay_ms: 0,
            error_status: 0,
            error_message: String::new(),
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn tool_call_seq_is_unique() {
        assert_ne!(next_tool_call_seq(), next_tool_call_seq());
    }

    #[test]
    fn fallback_reports_turn_and_step() {
        let input = ChatInput {
            model: "gpt-4o".to_string(),
            messages: vec![
                Message {
                    role: "user".to_string(),
                    text: "查一下天气".to_string(),
                    ..Message::default()
                },
                Message {
                    role: "assistant".to_string(),
                    tool_calls: vec![ToolCall {
                        id: "call_1".to_string(),
                        name: "fl_bash".to_string(),
                        arguments: json!({}),
                    }],
                    ..Message::default()
                },
                Message {
                    role: "tool".to_string(),
                    tool_call_id: Some("call_1".to_string()),
                    ..Message::default()
                },
            ],
            ..ChatInput::default()
        };
        let output = rule_to_output(None, &input);
        assert!(output.text.contains("turn=0"));
        assert!(output.text.contains("step=1"));
        assert_eq!(output.stop_kind, StopKind::Stop);
    }

    #[test]
    fn rule_tool_calls_get_unique_ids() {
        let mut rule = base_rule();
        rule.tool_calls = vec![
            ToolCallSpec {
                name: "first".to_string(),
                arguments: json!({}),
            },
            ToolCallSpec {
                name: "second".to_string(),
                arguments: json!({}),
            },
        ];
        rule.stop_kind = "tool_calls".to_string();
        let input = ChatInput {
            model: "gpt-4o".to_string(),
            ..ChatInput::default()
        };
        let output = rule_to_output(Some(&rule), &input);
        assert_eq!(output.tool_calls.len(), 2);
        assert_ne!(output.tool_calls[0].id, output.tool_calls[1].id);
    }

    #[test]
    fn rule_output_renders_templates() {
        let mut rule = base_rule();
        rule.response_text = "model={{model}}".to_string();
        rule.reasoning_text = "{{last_user}}".to_string();
        rule.tool_calls = vec![ToolCallSpec {
            name: "search".to_string(),
            arguments: json!({ "query": "{{last_user}}" }),
        }];
        rule.stop_kind = "tool_calls".to_string();
        let input = ChatInput {
            model: "gpt-4o".to_string(),
            messages: vec![Message {
                role: "user".to_string(),
                text: "你好".to_string(),
                ..Message::default()
            }],
            ..ChatInput::default()
        };

        let output = rule_to_output(Some(&rule), &input);
        assert_eq!(output.text, "model=gpt-4o");
        assert_eq!(output.reasoning, "你好");
        assert_eq!(output.tool_calls[0].arguments["query"], "你好");
    }

    #[test]
    fn injected_error_uses_rule_status_and_message() {
        let mut rule = base_rule();
        assert!(injected_error(&rule).is_none());

        rule.error_status = 429;
        let err = injected_error(&rule).expect("应注入错误");
        assert_eq!(err.status(), 429);
        assert!(err.message().contains("规则 r"));

        rule.error_message = "自定义错误".to_string();
        let err = injected_error(&rule).expect("应注入错误");
        assert_eq!(err.message(), "自定义错误");
    }
}
