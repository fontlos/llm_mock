//! 后端服务启动

use salvo::prelude::*;
use salvo::server::ServerHandle;
use tokio::signal;

use crate::api;

pub async fn serve(addr: String, max_body: usize) {
    tracing::info!("LLM Mock API and Dashboard: http://{addr}");
    let acceptor = TcpListener::new(addr).bind().await;
    let server = Server::new(acceptor);
    // 获取句柄用于停机
    let handler = server.handle();
    tokio::spawn(shutdown(handler));

    // 启动服务
    server
        .serve(api::router(max_body))
        .await;
}

async fn shutdown(handle: ServerHandle) {
    // Wait Shutdown Signal
    let ctrl_c = async {
        // Handle Ctrl+C signal
        signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        // Handle SIGTERM on Unix systems
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(windows)]
    let terminate = async {
        // Handle Ctrl+C on Windows (alternative implementation)
        signal::windows::ctrl_c()
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    // Wait for either signal to be received
    tokio::select! {
        _ = ctrl_c => tracing::info!("ctrl_c signal received"),
        _ = terminate => tracing::info!("terminate signal received"),
    };

    // Graceful Shutdown Server
    handle.stop_graceful(None);
}
