mod api;
mod cli;
mod db;
mod engine;
mod error;
mod protocol;
mod state;
mod utils;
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
            tracing::error!("Database initialization failed: {err}");
            std::process::exit(1);
        }
    };

    state::init(state::AppState::new(
        database,
        args.stream_chunk_size,
        args.stream_interval,
    ));

    let addr = format!("{}:{}", args.address, args.port);
    let acceptor = TcpListener::new(addr.clone()).bind().await;
    tracing::info!("LLM Mock API and Dashboard: http://{addr}");
    Server::new(acceptor)
        .serve(api::router(args.max_body_size))
        .await;
}
