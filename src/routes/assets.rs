use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::header::CONTENT_TYPE,
    response::Response,
    routing::get,
    Json, Router,
};

use crate::{
    client::API_BASE,
    error::{ApiError, ApiResult},
    state::AppState,
};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/cdn/projects/{id}", get(get_project_raw))
        .route("/cdn/assets/{md5ext}", get(get_asset))
        .route("/cdn/thumbnails/{id}", get(get_thumbnail))
        .route("/cdn/avatars/{uid}", get(get_avatar))
        .route("/cdn/studio-thumbnails/{id}", get(get_studio_thumbnail))
        .route("/extensions/list", get(list_extensions))
}

async fn proxy_bytes(
    client: &reqwest::Client,
    url: &str,
    content_type: &'static str,
) -> ApiResult<Response> {
    let res = client
        .get(url)
        .send()
        .await
        .map_err(|e| ApiError::Upstream(e.to_string()))?;
    if !res.status().is_success() {
        return Err(ApiError::Upstream(format!("{} -> {}", url, res.status())));
    }
    let bytes = res
        .bytes()
        .await
        .map_err(|e| ApiError::Upstream(e.to_string()))?;
    Response::builder()
        .header(CONTENT_TYPE, content_type)
        .body(axum::body::Body::from(bytes))
        .map_err(|e| ApiError::Upstream(e.to_string()))
}

async fn get_project_raw(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Response> {
    let meta_url = format!("{API_BASE}/projects/{id}");
    let meta: serde_json::Value = state.public.get_json(&meta_url, None).await?;
    let token = meta
        .get("project_token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| ApiError::Upstream("no project token".to_string()))?;
    let url = format!("https://projects.scratch.mit.edu/{id}?token={token}");
    proxy_bytes(&state.public.http, &url, "application/json").await
}

fn asset_content_type(md5ext: &str) -> &'static str {
    if md5ext.ends_with(".png") {
        "image/png"
    } else if md5ext.ends_with(".svg") {
        "image/svg+xml"
    } else if md5ext.ends_with(".wav") {
        "audio/wav"
    } else if md5ext.ends_with(".mp3") {
        "audio/mpeg"
    } else if md5ext.ends_with(".gif") {
        "image/gif"
    } else {
        "application/octet-stream"
    }
}

fn valid_md5ext(md5ext: &str) -> bool {
    if md5ext.is_empty() || md5ext.len() > 64 || md5ext.contains("..") {
        return false;
    }
    md5ext
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.')
}

async fn get_asset(
    State(state): State<Arc<AppState>>,
    Path(md5ext): Path<String>,
) -> ApiResult<Response> {
    if !valid_md5ext(&md5ext) {
        return Err(ApiError::BadRequest("invalid asset id".to_string()));
    }
    let url = format!("https://assets.scratch.mit.edu/internalapi/asset/{md5ext}/get/");
    proxy_bytes(
        &state.public.http,
        &url,
        asset_content_type(&md5ext),
    )
    .await
}

async fn get_thumbnail(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Response> {
    let url = format!("https://cdn2.scratch.mit.edu/get_image/project/{id}_480x360.png");
    proxy_bytes(&state.public.http, &url, "image/png").await
}

async fn get_avatar(
    State(state): State<Arc<AppState>>,
    Path(uid): Path<i64>,
) -> ApiResult<Response> {
    let url = format!("https://cdn2.scratch.mit.edu/get_image/user/{uid}_90x90.png");
    proxy_bytes(&state.public.http, &url, "image/png").await
}

async fn get_studio_thumbnail(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Response> {
    let url = format!("https://cdn2.scratch.mit.edu/get_image/gallery/{id}_170x100.png");
    proxy_bytes(&state.public.http, &url, "image/png").await
}

async fn list_extensions() -> ApiResult<Json<serde_json::Value>> {
    let exts = serde_json::json!([
        {"slug": "pen", "name": "Pen"},
        {"slug": "wedo2", "name": "LEGO WeDo 2.0"},
        {"slug": "microbit", "name": "micro:bit"},
        {"slug": "text2speech", "name": "Text to Speech"},
        {"slug": "translate", "name": "Translate"},
        {"slug": "videoSensing", "name": "Video Sensing"},
        {"slug": "music", "name": "Music"},
        {"slug": "boost", "name": "LEGO BOOST"},
        {"slug": "ev3", "name": "LEGO MINDSTORMS EV3"},
        {"slug": "makeymakey", "name": "Makey Makey"},
        {"slug": "gdxfor", "name": "Go Direct Force & Acceleration"},
    ]);
    Ok(Json(exts))
}
