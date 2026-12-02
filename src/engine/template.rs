//! 模板变量渲染.
//!
//! 只支持轻量占位符, 单遍扫描, 替换结果不会被再次展开:
//! `{{model}}` / `{{last_user}}` / `{{now}}`.

use serde_json::{Map, Value};

use crate::protocol::ir::ChatInput;
use crate::utils;

/// 渲染文本中的模板变量, 未知变量原样保留.
pub fn render(text: &str, input: &ChatInput) -> String {
    let now = utils::timestamp().to_string();
    let mut output = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(start) = rest.find("{{") {
        output.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            output.push_str("{{");
            rest = after;
            continue;
        };

        match &after[..end] {
            "model" => output.push_str(&input.model),
            "last_user" => output.push_str(input.last_user_text().unwrap_or("")),
            "now" => output.push_str(&now),
            name => {
                output.push_str("{{");
                output.push_str(name);
                output.push_str("}}");
            }
        }
        rest = &after[end + 2..];
    }

    output.push_str(rest);
    output
}

/// 递归渲染 JSON 中的字符串值, 键与其他类型保持不变.
pub fn render_json(value: &Value, input: &ChatInput) -> Value {
    match value {
        Value::String(text) => Value::String(render(text, input)),
        Value::Array(items) => {
            Value::Array(items.iter().map(|item| render_json(item, input)).collect())
        }
        Value::Object(map) => {
            let mut output = Map::with_capacity(map.len());
            for (key, item) in map {
                output.insert(key.clone(), render_json(item, input));
            }
            Value::Object(output)
        }
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::ir::Message;
    use serde_json::json;

    fn input_with_user(text: &str) -> ChatInput {
        ChatInput {
            model: "gpt-4o".to_string(),
            messages: vec![Message {
                role: "user".to_string(),
                text: text.to_string(),
                ..Message::default()
            }],
            ..ChatInput::default()
        }
    }

    #[test]
    fn renders_known_variables() {
        let input = input_with_user("你好");
        assert_eq!(
            render("model={{model}} user={{last_user}}", &input),
            "model=gpt-4o user=你好"
        );
    }

    #[test]
    fn keeps_unknown_and_unclosed_variables() {
        let input = input_with_user("hi");
        assert_eq!(render("{{unknown}}", &input), "{{unknown}}");
        assert_eq!(render("a{{b", &input), "a{{b");
    }

    #[test]
    fn now_is_unix_seconds() {
        let input = input_with_user("hi");
        let rendered = render("{{now}}", &input);
        assert!(rendered.parse::<i64>().is_ok());
    }

    #[test]
    fn inserted_text_is_not_expanded_again() {
        let input = input_with_user("{{model}}");
        assert_eq!(render("{{last_user}}", &input), "{{model}}");
    }

    #[test]
    fn renders_json_strings_recursively() {
        let input = input_with_user("你好");
        let value = json!({
            "text": "{{model}}",
            "list": ["{{last_user}}", 3],
            "flag": true,
        });
        let rendered = render_json(&value, &input);
        assert_eq!(rendered["text"], "gpt-4o");
        assert_eq!(rendered["list"][0], "你好");
        assert_eq!(rendered["list"][1], 3);
        assert_eq!(rendered["flag"], true);
    }
}
