use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::{Json, Router};
use serde_json::json;
use std::sync::Arc;

use crate::client::{API_BASE, SITE_BASE};
use crate::error::ApiResult;
use crate::models::PageQuery;
use crate::routes::util::{auth_from_headers, authed_get, cached_get, validate_segment};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/users/{user}", axum::routing::get(get_user))
        .route("/users/{user}/messages", axum::routing::get(get_messages))
        .route(
            "/users/{user}/messages/count",
            axum::routing::get(get_messages_count),
        )
        .route("/users/{user}/projects", axum::routing::get(get_projects))
        .route("/users/{user}/favorites", axum::routing::get(get_favorites))
        .route("/users/{user}/followers", axum::routing::get(get_followers))
        .route("/users/{user}/following", axum::routing::get(get_following))
        .route("/users/{user}/curating", axum::routing::get(get_curating))
        .route("/users/{user}/activity", axum::routing::get(get_activity))
        .route("/users/{user}/follow", axum::routing::post(follow))
        .route("/users/{user}/unfollow", axum::routing::post(unfollow))
        .route(
            "/users/{user}/isfollowing/{other}",
            axum::routing::get(is_following),
        )
}

async fn get_user(
    State(state): State<Arc<AppState>>,
    Path(user): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    validate_segment(&user)?;
    let url = format!("{API_BASE}/users/{user}");
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

async fn get_messages(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(user): Path<String>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let (username, auth) = auth_from_headers(&state, &headers)?;
    if !user.eq_ignore_ascii_case(&username) {
        return Err(crate::error::ApiError::Unauthorized);
    }
    validate_segment(&user)?;
    let url = format!(
        "{API_BASE}/users/{user}/messages?limit=40&offset={}",
        q.offset.unwrap_or(0)
    );
    let data = authed_get(&state, &url, &auth).await?;
    Ok(Json(data))
}

async fn get_messages_count(
    State(state): State<Arc<AppState>>,
    Path(user): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    validate_segment(&user)?;
    let url = format!("{API_BASE}/users/{user}/messages/count");
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

async fn get_projects(
    State(state): State<Arc<AppState>>,
    Path(user): Path<String>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let offset = q.offset.unwrap_or(0);
    let limit = q.limit.unwrap_or(20);
    validate_segment(&user)?;
    let url = format!("{API_BASE}/users/{user}/projects/?offset={offset}&limit={limit}");
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

async fn get_favorites(
    State(state): State<Arc<AppState>>,
    Path(user): Path<String>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let offset = q.offset.unwrap_or(0);
    let limit = q.limit.unwrap_or(20);
    validate_segment(&user)?;
    let url = format!("{API_BASE}/users/{user}/favorites/?offset={offset}&limit={limit}");
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

async fn get_followers(
    State(state): State<Arc<AppState>>,
    Path(user): Path<String>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let offset = q.offset.unwrap_or(0);
    let limit = q.limit.unwrap_or(20);
    validate_segment(&user)?;
    let url = format!("{API_BASE}/users/{user}/followers/?offset={offset}&limit={limit}");
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

async fn get_following(
    State(state): State<Arc<AppState>>,
    Path(user): Path<String>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let offset = q.offset.unwrap_or(0);
    let limit = q.limit.unwrap_or(20);
    validate_segment(&user)?;
    let url = format!("{API_BASE}/users/{user}/following/?offset={offset}&limit={limit}");
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

async fn get_curating(
    State(state): State<Arc<AppState>>,
    Path(user): Path<String>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let offset = q.offset.unwrap_or(0);
    let limit = q.limit.unwrap_or(20);
    validate_segment(&user)?;
    let url = format!("{API_BASE}/users/{user}/studios/curate/?offset={offset}&limit={limit}");
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

async fn get_activity(
    State(state): State<Arc<AppState>>,
    Path(user): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let url = format!("{SITE_BASE}/messages/ajax/user-activity/?user={user}&max=20");
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

async fn follow(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(user): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(&state, &headers)?;
    let url = format!(
        "{SITE_BASE}/site-api/users/followers/{user}/add/?usernames={}",
        auth.username
    );
    let body = json!({});
    crate::routes::util::egress_wait(&state, &url).await;
    let data = state.public.post_json(&url, &body, Some(&auth)).await?;
    Ok(Json(data))
}

async fn unfollow(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(user): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(&state, &headers)?;
    let url = format!(
        "{SITE_BASE}/site-api/users/followers/{user}/remove/?usernames={}",
        auth.username
    );
    let body = json!({});
    crate::routes::util::egress_wait(&state, &url).await;
    let data = state.public.post_json(&url, &body, Some(&auth)).await?;
    Ok(Json(data))
}

// only the first page of followings is scanned
async fn is_following(
    State(state): State<Arc<AppState>>,
    Path((user, other)): Path<(String, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    validate_segment(&user)?;
    let url = format!("{API_BASE}/users/{user}/following/?limit=40&offset=0");
    let data: serde_json::Value = cached_get(&state, &url).await?;
    let following = data
        .as_array()
        .map(|arr| {
            arr.iter().any(|u| {
                u.get("username")
                    .and_then(|v| v.as_str())
                    .map(|name| name.eq_ignore_ascii_case(&other))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false);
    Ok(Json(json!({"following": following})))
}
