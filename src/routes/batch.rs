use axum::extract::State;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

use futures::StreamExt;

use crate::error::{ApiError, ApiResult};
use crate::routes::util::{cached_get, url_encode};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/batch", axum::routing::post(batch))
}

#[derive(Deserialize)]
pub struct BatchReq {
    /// Paths relative to api.scratch.mit.edu, e.g. "/projects/104". Arbitrary hosts are rejected.
    pub paths: Vec<String>,
}

const MAX_BATCH: usize = 50;

// Fan-out GET, 50 paths max, 8 concurrent subfetches. Each subfetch uses cached_get.
async fn batch(
    State(state): State<Arc<AppState>>,
    Json(req): Json<BatchReq>,
) -> ApiResult<Json<Value>> {
    run_batch(state, req).await
}

async fn run_batch(state: Arc<AppState>, req: BatchReq) -> ApiResult<Json<Value>> {
    if req.paths.is_empty() {
        return Err(ApiError::BadRequest("empty paths".into()));
    }
    if req.paths.len() > MAX_BATCH {
        return Err(ApiError::BadRequest(format!("max {MAX_BATCH} paths per batch")));
    }

    let mut urls = Vec::with_capacity(req.paths.len());
    for p in &req.paths {
        if !p.starts_with('/')
            || p.starts_with("//")
            || p.contains("..")
            || p.contains("://")
            || p.contains('@')
            || p.len() > 200
        {
            return Err(ApiError::BadRequest(format!("invalid path: {p}")));
        }
        // reject control characters
        if p.chars().any(|c| c == '#' || c == ' ') {
            return Err(ApiError::BadRequest(format!("invalid path: {p}")));
        }
        urls.push(format!("{}{}", crate::client::API_BASE, p));
    }

    let futs: Vec<_> = urls
        .into_iter()
        .map(|url| {
            let state = state.clone();
            async move {
                match cached_get(&state, &url).await {
                    Ok(v) => Ok(v),
                    Err(e) => Err(e.to_string()),
                }
            }
        })
        .collect();

    let results: Vec<Result<Value, String>> = futures::stream::iter(futs)
        .buffered(8)
        .collect()
        .await;

    let out: Vec<Value> = results
        .into_iter()
        .map(|r| match r {
            Ok(v) => json!({"ok": true, "data": v}),
            Err(e) => json!({"ok": false, "error": e}),
        })
        .collect();

    Ok(Json(json!({
        "results": out,
        "count": out.len(),
    })))
}

/// POST /batch/projects {"ids": [104, 105, ...]}
#[derive(Deserialize)]
pub struct BatchIdsReq {
    pub ids: Vec<i64>,
}

async fn batch_projects(
    State(state): State<Arc<AppState>>,
    Json(req): Json<BatchIdsReq>,
) -> ApiResult<Json<Value>> {
    if req.ids.is_empty() || req.ids.len() > MAX_BATCH {
        return Err(ApiError::BadRequest(format!("1..{MAX_BATCH} ids")));
    }
    let paths: Vec<String> = req.ids.iter().map(|id| format!("/projects/{id}")).collect();
    run_batch(state, BatchReq { paths }).await
}

/// POST /batch/users {"usernames": ["griffpatch", ...]}
#[derive(Deserialize)]
pub struct BatchUsersReq {
    pub usernames: Vec<String>,
}

async fn batch_users(
    State(state): State<Arc<AppState>>,
    Json(req): Json<BatchUsersReq>,
) -> ApiResult<Json<Value>> {
    if req.usernames.is_empty() || req.usernames.len() > MAX_BATCH {
        return Err(ApiError::BadRequest(format!("1..{MAX_BATCH} usernames")));
    }
    let mut paths = Vec::new();
    for u in &req.usernames {
        crate::routes::util::validate_segment(u)?;
        paths.push(format!("/users/{}", url_encode(u)));
    }
    run_batch(state, BatchReq { paths }).await
}

pub fn extra_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/batch/projects", axum::routing::post(batch_projects))
        .route("/batch/users", axum::routing::post(batch_users))
}
