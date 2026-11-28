//! 命令行参数.

use clap::Parser;

/// 命令行参数.
#[derive(Debug, Clone, Parser)]
#[command(
    name = "llm_mock",
    version,
    about = "LLM Mock: 可配置固定响应的 LLM 测试服务"
)]
pub struct Args {
    /// 监听地址
    #[arg(short = 'a', long = "addr", default_value = "0.0.0.0")]
    pub address: String,
    /// 监听端口
    #[arg(short = 'p', long = "port", default_value_t = 8698)]
    pub port: u16,
    /// 数据库文件路径
    #[arg(long = "db", default_value = "data/llm_mock.db")]
    pub db: String,
}

/// 解析进程参数.
pub fn parse() -> Args {
    Args::parse()
}
