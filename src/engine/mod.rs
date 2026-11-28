//! 引擎层: 规则匹配与响应构造.

// TODO: 目录名与文件名同为 engine, 触发 clippy::module_inception. 改名为 pipeline 需要同步
// AGENTS.md 的目录说明. 替换条件: 下次重构引擎层时一并改名并移除该 allow.
#[allow(clippy::module_inception)]
pub mod engine;
pub mod matching;

pub use engine::{pick_rule, rule_to_output};
