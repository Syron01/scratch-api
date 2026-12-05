use std::sync::Arc;

use axum::{
    extract::{Path, Query},
    http::HeaderMap,
    routing::{get, post},
    Json, Router,
};

use crate::error::{ApiError, ApiResult};
use crate::models::{CloudSetReq, PageQuery};
use crate::routes::util::auth_from_headers;
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/cloud/{id}/logs", get(logs))
        .route("/cloud/{id}/logs-auth", get(logs_auth))
        .route("/cloud/{id}/stats", get(stats))
        .route("/cloud/set", post(set))
        .route("/cloud/ws-info", get(ws_info))
}

fn logs_url(id: i64, limit: i64, offset: i64) -> String {
    format!(
        "https://clouddata.scratch.mit.edu/logs?projectid={id}&limit={limit}&offset={offset}"
    )
}

async fn logs(
    Path(id): Path<i64>,
    Query(q): Query<PageQuery>,
    axum::extract::State(state): axum::extract::State<Arc<AppState>>,
) -> ApiResult<Json<serde_json::Value>> {
    let limit = q.limit.unwrap_or(100);
    let offset = q.offset.unwrap_or(0);
    let url = logs_url(id, limit, offset);
    let data = state.public.get_json(&url, None).await?;
    Ok(Json(data))
}

async fn logs_auth(
    Path(id): Path<i64>,
    Query(q): Query<PageQuery>,
    headers: HeaderMap,
    axum::extract::State(state): axum::extract::State<Arc<AppState>>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_username, auth) = auth_from_headers(&state, &headers)?;
    let limit = q.limit.unwrap_or(100);
    let offset = q.offset.unwrap_or(0);
    let url = logs_url(id, limit, offset);
    let data = state
        .public
        .get_json(&url, Some(&auth))
        .await?;
    Ok(Json(data))
}

async fn stats(
    Path(id): Path<i64>,
    axum::extract::State(state): axum::extract::State<Arc<AppState>>,
) -> ApiResult<Json<serde_json::Value>> {
    let url = logs_url(id, 100, 0);
    let data: serde_json::Value = state.public.get_json(&url, None).await?;

    let events = data.as_array().cloned().unwrap_or_default();
    let total_events = events.len();

    let mut users = std::collections::HashSet::new();
    let mut vars = std::collections::HashSet::new();
    for ev in &events {
        if let Some(u) = ev.get("user").and_then(|v| v.as_str()) {
            users.insert(u.to_string());
        }
        if let Some(n) = ev.get("name").and_then(|v| v.as_str()) {
            vars.insert(n.to_string());
        }
    }
    let mut variables: Vec<String> = vars.into_iter().collect();
    variables.sort();

    Ok(Json(serde_json::json!({
        "total_events": total_events,
        "unique_users": users.len(),
        "variables": variables,
        "note": "based on last 100 events"
    })))
}

// Cloud writes are websocket-only upstream; this endpoint rejects them. See /cloud/ws-info for the wire format.
async fn set(
    _headers: HeaderMap,
    axum::extract::State(_state): axum::extract::State<Arc<AppState>>,
    _body: Json<CloudSetReq>,
) -> ApiResult<Json<serde_json::Value>> {
    Err(ApiError::BadRequest(
        "cloud writes require a websocket session; see GET /cloud/ws-info".into(),
    ))
}

async fn ws_info() -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(serde_json::json!({
        "url": "wss://clouddata.scratch.mit.edu",
        "protocol": "scratch cloud",
        "params": {
            "project_id": "<project id>",
            "username": "<scratch username>"
        },
        "handshake": "method: handshake\nuser: <username>\nproject_id: <id>",
        "set_format": "method: set\nname: ☁ <var>\nvalue: <digits>\nproject_id: <id>\nuser: <username>"
    })))
}
