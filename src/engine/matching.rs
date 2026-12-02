//! 简单 glob 匹配, 只支持 '*' (任意长度) 与 '?' (单字符), 避免引入正则依赖.

use crate::db::models::Rule;
use crate::protocol::ir::{ChatInput, Protocol};

/// 判断规则是否命中请求, 所有已设置的条件之间是 AND 关系.
pub fn rule_matches(
    rule: &Rule,
    protocol: Protocol,
    input: &ChatInput,
    headers: &[(String, String)],
) -> bool {
    protocol_matches(&rule.protocol, protocol)
        && glob_match(&rule.model_pattern, &input.model)
        && last_user_matches(&rule.last_user_contains, input)
        && head_user_matches(&rule.head_user_contains, input)
        && turn_matches(rule.turn_index, input)
        && step_matches(rule.step_index, input)
        && last_tool_matches(&rule.last_tool_name, input)
        && message_count_matches(rule, input)
        && headers_match(&rule.headers_contains, headers)
}

fn protocol_matches(rule_protocol: &str, actual: Protocol) -> bool {
    rule_protocol == "any" || rule_protocol == actual.as_str()
}

fn last_user_matches(needle: &str, input: &ChatInput) -> bool {
    let needle = needle.trim();
    if needle.is_empty() {
        return true;
    }
    input
        .last_user_text()
        .is_some_and(|text| text.contains(needle))
}

fn head_user_matches(needle: &str, input: &ChatInput) -> bool {
    let needle = needle.trim();
    if needle.is_empty() {
        return true;
    }
    input
        .head_user_text()
        .is_some_and(|text| text.contains(needle))
}

fn turn_matches(expected: i64, input: &ChatInput) -> bool {
    expected < 0 || usize::try_from(expected).ok() == input.current_turn_index()
}

fn step_matches(expected: i64, input: &ChatInput) -> bool {
    expected < 0 || usize::try_from(expected).ok() == Some(input.step_index())
}

fn last_tool_matches(pattern: &str, input: &ChatInput) -> bool {
    let pattern = pattern.trim();
    if pattern.is_empty() {
        return true;
    }
    input
        .last_tool_name()
        .is_some_and(|name| glob_match(pattern, name))
}

fn message_count_matches(rule: &Rule, input: &ChatInput) -> bool {
    let count = i64::try_from(input.messages.len()).unwrap_or(i64::MAX);
    count >= rule.message_count_min
        && (rule.message_count_max < 0 || count <= rule.message_count_max)
}

fn headers_match(condition: &str, headers: &[(String, String)]) -> bool {
    let condition = condition.trim();
    if condition.is_empty() || condition == "{}" {
        return true;
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(condition) else {
        return false;
    };
    let Some(expected) = value.as_object() else {
        return false;
    };
    expected.iter().all(|(name, value)| {
        let Some(value) = value.as_str() else {
            return false;
        };
        headers.iter().any(|(header_name, header_value)| {
            header_name.eq_ignore_ascii_case(name) && header_value.contains(value)
        })
    })
}

/// 大小写不敏感的 glob 匹配.
pub fn glob_match(pattern: &str, value: &str) -> bool {
    let pattern: Vec<char> = pattern.to_lowercase().chars().collect();
    let value: Vec<char> = value.to_lowercase().chars().collect();

    // 经典双指针回溯: 记录最近一个 '*' 的位置, 避免递归爆炸.
    let (mut pi, mut vi) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut mark = 0usize;

    while vi < value.len() {
        if pi < pattern.len() && (pattern[pi] == '?' || pattern[pi] == value[vi]) {
            pi += 1;
            vi += 1;
        } else if pi < pattern.len() && pattern[pi] == '*' {
            star = Some(pi);
            pi += 1;
            mark = vi;
        } else if let Some(star_pos) = star {
            pi = star_pos + 1;
            mark += 1;
            vi = mark;
        } else {
            return false;
        }
    }

    while pi < pattern.len() && pattern[pi] == '*' {
        pi += 1;
    }
    pi == pattern.len()
}

#[cfg(test)]
mod tests {
    use super::{glob_match, rule_matches};
    use crate::db::models::Rule;
    use crate::protocol::ir::{ChatInput, Message, Protocol, ToolCall};
    use serde_json::json;

    fn rule() -> Rule {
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

    fn message(role: &str, text: &str) -> Message {
        Message {
            role: role.to_string(),
            text: text.to_string(),
            ..Message::default()
        }
    }

    fn chain_input(round: usize) -> ChatInput {
        let mut messages = vec![message("user", "链头任务")];
        for index in 0..round {
            messages.push(Message {
                role: "assistant".to_string(),
                tool_calls: vec![ToolCall {
                    id: format!("call_{index}"),
                    name: "fl_bash".to_string(),
                    arguments: json!({}),
                }],
                ..Message::default()
            });
            messages.push(Message {
                role: "user".to_string(),
                tool_call_id: Some(format!("call_{index}")),
                ..Message::default()
            });
        }
        ChatInput {
            model: "gpt-4o".to_string(),
            messages,
            ..ChatInput::default()
        }
    }

    #[test]
    fn matches_wildcards() {
        assert!(glob_match("*", "gpt-4o"));
        assert!(glob_match("gpt-4*", "GPT-4o-mini"));
        assert!(glob_match("claude-?-5", "claude-3-5"));
        assert!(!glob_match("gpt-4*", "claude-3"));
        assert!(glob_match("", ""));
        assert!(!glob_match("", "x"));
    }

    #[test]
    fn matches_head_only() {
        let mut input = chain_input(0);
        input
            .messages
            .push(message("tool", "链头任务 出现在工具结果里"));
        let mut rule = rule();
        rule.head_user_contains = "链头任务".to_string();
        assert!(rule_matches(&rule, Protocol::OpenAi, &input, &[]));

        rule.head_user_contains = "工具结果".to_string();
        assert!(!rule_matches(&rule, Protocol::OpenAi, &input, &[]));
    }

    #[test]
    fn matches_step_and_last_tool() {
        let input = chain_input(2);
        let mut rule = rule();
        rule.step_index = 2;
        rule.last_tool_name = "fl_*".to_string();
        assert!(rule_matches(&rule, Protocol::OpenAi, &input, &[]));

        rule.step_index = 1;
        assert!(!rule_matches(&rule, Protocol::OpenAi, &input, &[]));
        rule.step_index = 2;
        rule.last_tool_name = "other".to_string();
        assert!(!rule_matches(&rule, Protocol::OpenAi, &input, &[]));
    }

    #[test]
    fn step_matches_again_in_second_turn() {
        let mut input = chain_input(2);
        input.messages.push(message("assistant", "第一轮结束"));
        input.messages.push(message("user", "第二轮"));
        input.messages.push(Message {
            role: "assistant".to_string(),
            tool_calls: vec![ToolCall {
                id: "call_second".to_string(),
                name: "fl_bash".to_string(),
                arguments: json!({}),
            }],
            ..Message::default()
        });
        input.messages.push(Message {
            role: "user".to_string(),
            tool_call_id: Some("call_second".to_string()),
            ..Message::default()
        });

        let mut rule = rule();
        rule.step_index = 0;
        assert!(!rule_matches(&rule, Protocol::OpenAi, &input, &[]));
        rule.step_index = 1;
        assert!(rule_matches(&rule, Protocol::OpenAi, &input, &[]));
        rule.last_tool_name = "fl_bash".to_string();
        assert!(rule_matches(&rule, Protocol::OpenAi, &input, &[]));
    }

    #[test]
    fn turn_index_scopes_rules() {
        let mut input = chain_input(1);
        input.messages.push(message("assistant", "第一轮结束"));
        input.messages.push(message("user", "第二轮"));

        let mut rule = rule();
        rule.turn_index = 1;
        assert!(rule_matches(&rule, Protocol::OpenAi, &input, &[]));
        rule.turn_index = 0;
        assert!(!rule_matches(&rule, Protocol::OpenAi, &input, &[]));
        rule.turn_index = -1;
        assert!(rule_matches(&rule, Protocol::OpenAi, &input, &[]));
    }

    #[test]
    fn last_user_contains_ignores_previous_turn() {
        let mut input = chain_input(0);
        input.messages.push(message("assistant", "第一轮结束"));
        input.messages.push(message("user", "第二轮"));

        let mut rule = rule();
        rule.last_user_contains = "第一轮".to_string();
        assert!(!rule_matches(&rule, Protocol::OpenAi, &input, &[]));
        rule.last_user_contains = "第二轮".to_string();
        assert!(rule_matches(&rule, Protocol::OpenAi, &input, &[]));
    }

    #[test]
    fn matches_message_count_and_headers() {
        let input = chain_input(1);
        let headers = vec![
            ("X-Trace".to_string(), "abc-123".to_string()),
            ("Content-Type".to_string(), "application/json".to_string()),
        ];
        let mut rule = rule();
        rule.message_count_min = 3;
        rule.message_count_max = 3;
        rule.headers_contains = r#"{"x-trace":"abc","content-type":"json"}"#.to_string();
        assert!(rule_matches(&rule, Protocol::OpenAi, &input, &headers));

        rule.headers_contains = r#"{"x-trace":"missing"}"#.to_string();
        assert!(!rule_matches(&rule, Protocol::OpenAi, &input, &headers));
    }

    #[test]
    fn protocol_is_part_of_match() {
        let input = chain_input(0);
        let mut rule = rule();
        rule.protocol = "anthropic".to_string();
        assert!(!rule_matches(&rule, Protocol::OpenAi, &input, &[]));
        assert!(rule_matches(&rule, Protocol::Anthropic, &input, &[]));
    }
}
