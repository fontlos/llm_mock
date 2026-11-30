//! 命令行参数

use clap::Parser;

/// 请求体默认上限, 8 MiB
pub const DEFAULT_MAX_BODY_SIZE: usize = 8 * 1024 * 1024;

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
    pub stream_chunk: usize,
    /// 流式事件之间的间隔 (毫秒), 0 表示不等待
    #[arg(long = "stream-interval", default_value_t = 20)]
    pub stream_interval: u64,
    /// 请求体大小上限 (字节)
    #[arg(long = "max-body-size", default_value_t = DEFAULT_MAX_BODY_SIZE)]
    pub max_body: usize,
}

/// 解析进程参数
pub fn parse() -> Args {
    Args::parse()
}
