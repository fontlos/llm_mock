//! 引擎层: 规则匹配与响应构造.

pub mod matching;
mod pipeline;

pub use pipeline::{pick_rule, rule_to_output};
