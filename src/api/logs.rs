//! 请求日志采集: 只保存摘要

use std::time::Duration;

use serde_json::json;

use crate::db::logs as db_logs;
use crate::db::logs::short_error;
use crate::db::models::{NewRequestLog, Rule};
use crate::protocol::ir::{ChatInput, ChatOutput, Protocol};
use crate::state::AppState;

/// 摘要字段的最大字符数
const SUMMARY_LIMIT: usize = 240;

fn truncate(text: &str, limit: usize) -> String {
    let mut chars = text.chars();
    let prefix: String = chars.by_ref().take(limit).collect();
    if chars.next().is_some() {
        format!("{prefix}...")
    } else {
        prefix
    }
}

fn elapsed_ms(elapsed: Duration) -> i64 {
    i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
}

fn tokens(value: usize) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

/// 请求摘要: 消息数, 工具数, 最后一条消息
fn summarize_input(input: &ChatInput) -> String {
    let last = input.messages.last();
    json!({
        "messages": input.messages.len(),
        "turn": input.current_turn_index(),
        "step": input.step_index(),
        "tools": input.tool_names.len(),
        "system": truncate(input.system.as_deref().unwrap_or_default(), 80),
        "last_role": last.map(|message| message.role.as_str()).unwrap_or_default(),
        "last_text": truncate(last.map(|message| message.text.as_str()).unwrap_or_default(), 160),
    })
    .to_string()
}

/// 响应摘要: 正文, 思考, 工具名与结束原因
fn summarize_output(output: &ChatOutput) -> String {
    let tool_names = output
        .tool_calls
        .iter()
        .map(|call| call.name.as_str())
        .collect::<Vec<_>>();
    json!({
        "text": truncate(&output.text, 160),
        "reasoning": truncate(&output.reasoning, 80),
        "tool_calls": tool_names,
        "stop": output.stop_kind.as_str(),
    })
    .to_string()
}

async fn save(app: &AppState, mut entry: NewRequestLog) {
    entry.request_summary = truncate(&entry.request_summary, SUMMARY_LIMIT);
    entry.response_summary = truncate(&entry.response_summary, SUMMARY_LIMIT);
    if let Err(err) = db_logs::insert(&app.db, &entry).await {
        // 日志失败不能影响正常响应, 只记录警告
        tracing::warn!("请求日志写入失败: {err}");
    }
}

/// 记录一次成功的协议响应
pub async fn record_success(
    app: &AppState,
    protocol: Protocol,
    input: &ChatInput,
    rule: Option<&Rule>,
    output: &ChatOutput,
    status: u16,
    elapsed: Duration,
) {
    let (rule_id, rule_name) = match rule {
        Some(rule) => (Some(rule.id), rule.name.clone()),
        None => (None, String::new()),
    };
    save(
        app,
        NewRequestLog {
            protocol: protocol.as_str().to_string(),
            model: input.model.clone(),
            rule_id,
            rule_name,
            stream: input.stream,
            status: i64::from(status),
            duration_ms: elapsed_ms(elapsed),
            request_summary: summarize_input(input),
            response_summary: summarize_output(output),
            prompt_tokens: tokens(output.prompt_tokens),
            completion_tokens: tokens(output.completion_tokens),
        },
    )
    .await;
}

/// 记录一次命中规则后注入错误的请求, 保留规则归属
pub async fn record_rule_error(
    app: &AppState,
    protocol: Protocol,
    input: &ChatInput,
    rule: &Rule,
    status: u16,
    elapsed: Duration,
    message: &str,
) {
    save(
        app,
        NewRequestLog {
            protocol: protocol.as_str().to_string(),
            model: input.model.clone(),
            rule_id: Some(rule.id),
            rule_name: rule.name.clone(),
            stream: input.stream,
            status: i64::from(status),
            duration_ms: elapsed_ms(elapsed),
            request_summary: summarize_input(input),
            response_summary: short_error(message),
            prompt_tokens: 0,
            completion_tokens: 0,
        },
    )
    .await;
}

/// 记录一次未能生成响应的协议请求
pub async fn record_error(
    app: &AppState,
    protocol: Protocol,
    model: &str,
    stream: bool,
    status: u16,
    elapsed: Duration,
    message: &str,
) {
    save(
        app,
        NewRequestLog {
            protocol: protocol.as_str().to_string(),
            model: model.to_string(),
            rule_id: None,
            rule_name: String::new(),
            stream,
            status: i64::from(status),
            duration_ms: elapsed_ms(elapsed),
            request_summary: String::new(),
            response_summary: short_error(message),
            prompt_tokens: 0,
            completion_tokens: 0,
        },
    )
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_keeps_char_boundaries() {
        assert_eq!(truncate("你好世界", 2), "你好...");
        assert_eq!(truncate("abc", 3), "abc");
    }
}
