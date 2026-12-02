//! A local preview server for the built site. It only listens on 127.0.0.1.

use std::net::SocketAddr;
use std::path::Path;

use axum::Router;
use axum::http::StatusCode;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_status::SetStatus;

pub async fn serve(dist: &Path, port: u16) -> std::io::Result<()> {
    let not_found = SetStatus::new(ServeFile::new(dist.join("404.html")), StatusCode::NOT_FOUND);
    let files = ServeDir::new(dist).not_found_service(not_found);
    let app = Router::new().fallback_service(files);
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(address).await?;
    println!("docs: http://{address}  (Ctrl+C to stop)");
    axum::serve(listener, app).await
}
