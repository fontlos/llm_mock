mod api;
mod cli;
mod db;
mod engine;
mod error;
mod protocol;
mod server;
mod state;
mod utils;
mod web;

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
        args.stream_chunk,
        args.stream_interval,
    ));

    let addr = format!("{}:{}", args.address, args.port);
    server::serve(addr, args.max_body).await;
}
