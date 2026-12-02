//! 引擎层: 规则匹配与响应构造.

pub mod matching;
mod pipeline;
pub mod template;

pub use pipeline::{apply_delay, injected_error, pick_rule, rule_to_output};
