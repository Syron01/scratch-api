use axum::extract::{Path, Query, State};
use axum::{Json, Router};
use serde_json::{json, Value};
use std::sync::Arc;

use crate::client::{API_BASE, SITE_BASE};
use crate::error::ApiResult;
use crate::models::{PageQuery, TranslateQuery};
use crate::state::AppState;
use crate::routes::util::{cached_get, validate_segment};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/news", axum::routing::get(get_news))
        .route(
            "/frontpage/featured-projects",
            axum::routing::get(get_featured),
        )
        .route("/stats/daily", axum::routing::get(get_stats_daily))
        .route("/translate", axum::routing::get(get_translate))
        .route("/healthy", axum::routing::get(get_healthy))
        .route(
            "/check-username/{name}",
            axum::routing::get(check_username),
        )
        // superseded by /cdn/assets/{md5ext}
        .route("/avatar/{user}", axum::routing::get(get_avatar))
        .route(
            "/project-thumbnail/{id}",
            axum::routing::get(get_project_thumbnail),
        )
}

async fn get_news(
    State(state): State<Arc<AppState>>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<Value>> {
    let offset = q.offset.unwrap_or(0);
    let limit = q.limit.unwrap_or(20);
    let url = format!("{API_BASE}/news?offset={offset}&limit={limit}");
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

// frontpage proxy
async fn get_featured(State(state): State<Arc<AppState>>) -> ApiResult<Json<Value>> {
    let url = format!("{API_BASE}/proxy/featured");
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

// daily stats JSON used by scratch.mit.edu/statistics
async fn get_stats_daily(State(state): State<Arc<AppState>>) -> ApiResult<Json<Value>> {
    let url = format!("{API_BASE}/statistics/data/daily/");
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

// translate service; params: language, text, optional from
async fn get_translate(
    State(state): State<Arc<AppState>>,
    Query(q): Query<TranslateQuery>,
) -> ApiResult<Json<Value>> {
    let text = urlencoding(&q.text);
    let mut url = format!(
        "https://translate-service.scratch.mit.edu/translate?language={}&text={}",
        urlencoding(&q.to),
        text
    );
    if let Some(from) = &q.from {
        if !from.is_empty() {
            url.push_str(&format!("&from={}", urlencoding(from)));
        }
    }
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

async fn get_healthy(State(state): State<Arc<AppState>>) -> ApiResult<Json<Value>> {
    let url = format!("{API_BASE}/health");
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

// returns [{"username":"available"|"taken"}]
async fn check_username(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> ApiResult<Json<Value>> {
    validate_segment(&name)?;
    let url = format!("{SITE_BASE}/accounts/check_username/{name}/");
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

// avatar image URLs from the profile
async fn get_avatar(
    State(state): State<Arc<AppState>>,
    Path(user): Path<String>,
) -> ApiResult<Json<Value>> {
    validate_segment(&user)?;
    let url = format!("{API_BASE}/users/{user}");
    let data: Value = cached_get(&state, &url).await?;
    let images = data
        .get("profile")
        .and_then(|p| p.get("images"))
        .cloned()
        .unwrap_or_else(|| json!({}));
    Ok(Json(images))
}

// project "images" object
async fn get_project_thumbnail(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let url = format!("{API_BASE}/projects/{id}");
    let data: Value = cached_get(&state, &url).await?;
    let images = data.get("images").cloned().unwrap_or_else(|| json!({}));
    Ok(Json(images))
}

fn urlencoding(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
