use axum::response::Html;
use axum::Router;
use axum::routing::get;
use std::sync::Arc;
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/", get(index))
        .route("/docs", get(docs))
        .route("/healthz", get(healthz))
}

async fn index() -> Html<&'static str> { Html(include_str!("../../static/index.html")) }
async fn docs() -> Html<&'static str> { Html(include_str!("../../static/docs.html")) }
async fn healthz() -> &'static str { "ok" }
