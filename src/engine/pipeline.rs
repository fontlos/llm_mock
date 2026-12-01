//! 为请求匹配规则构造响应

use crate::db::models::Rule;
use crate::db::{Db, rules};
use crate::engine::matching::glob_match;
use crate::error::Result;
use crate::protocol::ir::{ChatInput, ChatOutput, Protocol, StopKind, ToolCall};
use crate::utils;

/// 选出第一条满足条件的启用规则, 无命中返回 None.
pub async fn pick_rule(db: &Db, protocol: Protocol, input: &ChatInput) -> Result<Option<Rule>> {
    let enabled_rules = rules::list_enabled(db).await?;
    Ok(enabled_rules.into_iter().find(|rule| {
        protocol_matches(&rule.protocol, protocol)
            && glob_match(&rule.model_pattern, &input.model)
            && user_matches(&rule.user_contains, input)
    }))
}

fn protocol_matches(rule_protocol: &str, actual: Protocol) -> bool {
    rule_protocol == "any" || rule_protocol == actual.as_str()
}

fn user_matches(needle: &str, input: &ChatInput) -> bool {
    let needle = needle.trim();
    if needle.is_empty() {
        return true;
    }
    input
        .messages
        .iter()
        .any(|message| message.text.contains(needle))
}

/// 把规则转成统一输出. 无命中时给一条可识别的默认回复.
pub fn rule_to_output(rule: Option<&Rule>, input: &ChatInput) -> ChatOutput {
    let prompt_tokens = prompt_len(input);

    match rule {
        Some(rule) => {
            let tool_calls = rule
                .tool_calls
                .iter()
                .enumerate()
                .map(|(index, spec)| ToolCall {
                    // TODO: 这应该只会在多轮会话完成前的调试中遇到, 完成多轮会话后可以看看能否移除
                    // 固定 id 会导致同一会话中第二次工具调用被 Agent 框架当成重复事件丢弃
                    // 加入时间戳增加稳定性, 提高可复现性
                    id: format!("call_mock_{index}_{}", utils::timestamp()),
                    name: spec.name.clone(),
                    arguments: normalize_arguments(&spec.arguments),
                })
                .collect::<Vec<_>>();
            let stop_kind = StopKind::parse(&rule.stop_kind);
            let reasoning = rule.reasoning_text.clone();
            let completion_tokens = ChatOutput::estimate_tokens(&rule.response_text)
                + ChatOutput::estimate_tokens(&reasoning);
            ChatOutput {
                text: rule.response_text.clone(),
                reasoning,
                completion_tokens,
                tool_calls,
                stop_kind,
                prompt_tokens,
            }
        }
        None => {
            let text = format!(
                "[llm-mock] 未命中任何规则 (model={}, messages={})",
                input.model,
                input.messages.len()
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
