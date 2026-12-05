use axum::{
    extract::{Query, State},
    http::HeaderMap,
    routing::get,
    Json, Router,
};
use serde_json::Value;
use std::sync::Arc;

use crate::{
    client::{API_BASE, SITE_BASE},
    error::ApiResult,
    models::PageQuery,
    routes::util::{auth_from_headers, authed_get},
    state::AppState,
};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/messages", get(messages))
        .route("/messages/count", get(messages_count))
        .route("/messages/admin", get(messages_admin))
        .route("/messages/all", get(messages_all))
        .route("/messages/filter", get(messages_filter))
        .route("/me", get(me_profile))
        .route("/me/projects/unshared", get(me_unshared_projects))
        .route("/me/backpack", get(me_backpack))
        .route("/me/classrooms", get(me_classrooms))
        .route("/me/studios", get(me_studios))
}

/// Query for /messages/filter: type narrowing (follow, studioactivity, etc).
#[derive(serde::Deserialize)]
pub struct MessageFilterQuery {
    #[serde(default)]
    pub offset: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub kind: Option<String>, // e.g. "followuser", "loveproject", "studioactivity"
}

// known types: commentproject, commentprofile, commentstudio, followuser, loveproject, remixproject, curatorinvite, studioactivity, addprojecttostudio, forumpost, becameownerstudio
async fn messages_filter(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<MessageFilterQuery>,
) -> ApiResult<Json<Value>> {
    let (username, auth) = auth_from_headers(&state, &headers)?;
    let limit = q.limit.unwrap_or(40).min(40);
    let offset = q.offset.unwrap_or(0);
    let url = format!("{API_BASE}/users/{username}/messages?limit={limit}&offset={offset}");
    let v = authed_get(&state, &url, &auth).await?;
    let filtered = match (&q.kind, v.as_array()) {
        (Some(kind), Some(arr)) => {
            let kind_lc = kind.to_lowercase();
            let out: Vec<Value> = arr
                .iter()
                .filter(|m| {
                    m.get("type")
                        .and_then(|t| t.as_str())
                        .map(|t| t.to_lowercase().contains(&kind_lc))
                        .unwrap_or(false)
                })
                .cloned()
                .collect();
            Value::Array(out)
        }
        _ => v,
    };
    Ok(Json(filtered))
}

// messages + count + profile in one parallel fetch.
async fn messages_all(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let (username, auth) = auth_from_headers(&state, &headers)?;
    let msgs_url = format!("{API_BASE}/users/{username}/messages?limit=40&offset=0");
    let count_url = format!("{API_BASE}/users/{username}/messages/count");
    let me_url = format!("{API_BASE}/users/{username}");

    let (m, c, me) = tokio::join!(
        authed_get(&state, &msgs_url, &auth),
        authed_get(&state, &count_url, &auth),
        authed_get(&state, &me_url, &auth),
    );
    // hard-fail only on the messages fetch
    let m = m?;
    Ok(Json(serde_json::json!({
        "messages": m,
        "count": c.unwrap_or(Value::Null),
        "profile": me.unwrap_or(Value::Null),
    })))
}

async fn messages(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<Value>> {
    let (username, auth) = auth_from_headers(&state, &headers)?;
    let limit = q.limit.unwrap_or(40);
    let offset = q.offset.unwrap_or(0);
    let url = format!("{API_BASE}/users/{username}/messages?limit={limit}&offset={offset}");
    let v = authed_get(&state, &url, &auth).await?;
    Ok(Json(v))
}

async fn messages_count(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let (username, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{API_BASE}/users/{username}/messages/count");
    let v = authed_get(&state, &url, &auth).await?;
    Ok(Json(v))
}

// undocumented upstream endpoint
async fn messages_admin(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let (username, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{API_BASE}/users/{username}/messages/admin");
    let v = authed_get(&state, &url, &auth).await?;
    Ok(Json(v))
}

async fn me_profile(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let (username, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{API_BASE}/users/{username}");
    let v = authed_get(&state, &url, &auth).await?;
    Ok(Json(v))
}

// requires the site session cookie; returns all projects including unshared
async fn me_unshared_projects(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let (_username, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{SITE_BASE}/site-api/projects/all/");
    let v = authed_get(&state, &url, &auth).await?;
    Ok(Json(v))
}

// undocumented upstream endpoint
async fn me_backpack(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let (username, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{SITE_BASE}/site-api/backpack/{username}/");
    let v = authed_get(&state, &url, &auth).await?;
    Ok(Json(v))
}

// undocumented upstream endpoint
async fn me_classrooms(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let (_username, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{SITE_BASE}/site-api/classrooms/all/");
    let v = authed_get(&state, &url, &auth).await?;
    Ok(Json(v))
}

// returns all studios; ownership not filtered
async fn me_studios(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let (_username, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{SITE_BASE}/site-api/galleries/all/");
    let v = authed_get(&state, &url, &auth).await?;
    Ok(Json(v))
}
