//! 命令行参数

use clap::Parser;

/// 命令行参数
#[derive(Debug, Clone, Parser)]
#[command(name = "llm_mock", version, about = "LLM Mock: LLM 测试服务")]
pub struct Args {
    /// 绑定主机
    #[arg(short, long = "addr", default_value = "0.0.0.0")]
    pub address: String,
    /// 监听端口
    #[arg(short, long, default_value_t = 8000)]
    pub port: u16,
    /// 数据库文件路径
    #[arg(long = "db", default_value = "data/llm_mock.db")]
    pub db: String,
    /// 流式文本每块的字符数
    #[arg(long = "stream-chunk-size", default_value_t = 8)]
    pub stream_chunk_size: usize,
    /// 流式事件之间的间隔 (毫秒), 0 表示不等待
    #[arg(long = "stream-interval-ms", default_value_t = 20)]
    pub stream_interval_ms: u64,
}

/// 解析进程参数
pub fn parse() -> Args {
    Args::parse()
}
