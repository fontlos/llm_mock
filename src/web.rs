//! Dashboard 及其内嵌静态资源

use rust_embed::RustEmbed;
use salvo::http::{HeaderValue, StatusCode};
use salvo::prelude::*;

#[derive(RustEmbed)]
#[folder = "web/"]
struct Assets;

fn mime_for(path: &str) -> &'static str {
    match path.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "application/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        _ => "application/octet-stream",
    }
}

/// 尝试返回内嵌文件, 命中返回 true.
fn serve(name: &str, res: &mut Response) -> bool {
    let Some(file) = Assets::get(name) else {
        return false;
    };
    res.status_code(StatusCode::OK);
    res.body(file.data.to_vec());
    res.headers_mut()
        .insert("content-type", HeaderValue::from_static(mime_for(name)));
    true
}

/// Dashboard 与内嵌静态资源, 根路径返回 index.html, 文件不存在返回 404
#[handler]
pub async fn assets(req: &mut Request, res: &mut Response) {
    let path = req.param::<String>("rest").unwrap_or_default();
    let name = if path.is_empty() {
        "index.html"
    } else {
        path.as_str()
    };

    // 禁止路径穿越
    if name.contains("..") {
        res.status_code(StatusCode::NOT_FOUND);
        res.render(Text::Plain("Not found"));
        return;
    }

    if serve(name, res) {
        return;
    }

    res.status_code(StatusCode::NOT_FOUND);
    res.render(Text::Plain("Not found"));
}
