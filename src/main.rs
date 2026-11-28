use clap::Parser;
use salvo::prelude::*;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Address to listen on
    #[arg(short, long, default_value = "0.0.0.0")]
    address: String,
    /// Port to listen on
    #[arg(short, long, default_value = "8698")]
    port: u16,
}

// Handler for English greeting
#[handler]
async fn hello() -> &'static str {
    "Hello World"
}

#[tokio::main]
async fn main() {
    // Initialize logging subsystem
    tracing_subscriber::fmt().init();

    let args = Args::parse();

    let addr = format!("{}:{}", args.address, args.port);
    let acceptor = TcpListener::new(addr).bind().await;

    let router = Router::new()
        .get(hello);

    // Start serving requests
    Server::new(acceptor).serve(router).await;
}