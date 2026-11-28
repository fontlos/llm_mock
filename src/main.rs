//! LLM Mock 服务入口.

mod api;
mod cli;
mod db;
mod engine;
mod error;
mod protocol;
mod state;
mod web;

use salvo::prelude::*;

#[tokio::main]
async fn main() {
    let args = cli::parse();
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let database = match db::Db::open(&args.db).await {
        Ok(database) => database,
        Err(err) => {
            tracing::error!("数据库初始化失败: {err}");
            std::process::exit(1);
        }
    };
    state::init(state::AppState::new(database));

    let addr = format!("{}:{}", args.address, args.port);
    let acceptor = TcpListener::new(addr.clone()).bind().await;
    tracing::info!("LLM Mock 已启动: http://{addr}");
    Server::new(acceptor).serve(api::router()).await;
}
