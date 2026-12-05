use axum::extract::State;
use axum::http::HeaderMap;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

use crate::client::SITE_BASE;
use crate::error::ApiResult;
use crate::routes::util::auth_from_headers;
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/accounts/change-password",
            axum::routing::post(change_password),
        )
        .route("/accounts/session", axum::routing::get(accounts_session))
        .route("/utils/user-agent", axum::routing::get(utils_user_agent))
        .route("/utils/ping", axum::routing::get(utils_ping))
        .route("/utils/version", axum::routing::get(utils_version))
        .route(
            "/utils/validate-username",
            axum::routing::post(utils_validate_username),
        )
        .route("/utils/endpoints", axum::routing::get(utils_endpoints))
}

#[derive(Deserialize)]
struct ChangePasswordReq {
    old_password: String,
    new_password: String,
}

// upstream is a form endpoint; JSON body may be rejected
async fn change_password(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<ChangePasswordReq>,
) -> ApiResult<Json<Value>> {
    let (_username, auth) = auth_from_headers(&state, &headers)?;
    let body = json!({
        "old_password": req.old_password,
        "new_password": req.new_password,
    });
    let url = format!("{SITE_BASE}/accounts/password_change/");
    crate::routes::util::egress_wait(&state, &url).await;
    let data = state.public.post_json(&url, &body, Some(&auth)).await?;
    Ok(Json(data))
}

// GET scratch.mit.edu/session/ with the session cookie
async fn accounts_session(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let (_username, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{SITE_BASE}/session/");
    let data = state.public.get_json(&url, Some(&auth)).await?;
    Ok(Json(data))
}

async fn utils_user_agent(headers: HeaderMap) -> ApiResult<Json<Value>> {
    let ua = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    Ok(Json(json!({ "user_agent": ua })))
}

async fn utils_ping() -> ApiResult<Json<Value>> {
    Ok(Json(json!({ "ok": true, "ts": chrono::Utc::now().timestamp() })))
}

async fn utils_version() -> ApiResult<Json<Value>> {
    Ok(Json(json!({
        "name": "scratch-api",
        "version": env!("CARGO_PKG_VERSION"),
    })))
}

#[derive(Deserialize)]
struct ValidateUsernameReq {
    username: String,
}

// scratch usernames: 3-20 chars, alnum + _ -
async fn utils_validate_username(
    Json(req): Json<ValidateUsernameReq>,
) -> ApiResult<Json<Value>> {
    let u = req.username.trim();
    let (valid, reason) = if u.len() < 3 {
        (false, Some("username must be at least 3 characters"))
    } else if u.len() > 20 {
        (false, Some("username must be at most 20 characters"))
    } else if !u
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        (false, Some("username may only contain letters, digits, underscore and hyphen"))
    } else {
        (true, None::<&str>)
    };
    Ok(Json(json!({ "valid": valid, "reason": reason })))
}

// static catalog of exposed endpoint paths, grouped by category.
async fn utils_endpoints() -> ApiResult<Json<Value>> {
    Ok(Json(json!({
        "auth": [
            "POST /auth/login",
            "POST /auth/logout",
            "GET /auth/session"
        ],
        "users": [
            "GET /users/{user}",
            "GET /users/{user}/messages (auth)",
            "GET /users/{user}/messages/count",
            "GET /users/{user}/projects",
            "GET /users/{user}/favorites",
            "GET /users/{user}/followers",
            "GET /users/{user}/following",
            "GET /users/{user}/curating",
            "GET /users/{user}/activity",
            "POST /users/{user}/follow (auth)",
            "POST /users/{user}/unfollow (auth)",
            "GET /users/{user}/isfollowing/{other}"
        ],
        "projects": [
            "GET /projects/{id}",
            "GET /projects/{id}/remixes",
            "GET /projects/{id}/studios",
            "GET /projects/{id}/comments",
            "GET /projects/{id}/comment-replies/{cid}",
            "GET /projects/{id}/visibility",
            "GET /projects/search?q=",
            "GET /projects/explore?mode=&q=",
            "GET /project-json/{id}",
            "POST /projects/{id}/love (auth)",
            "POST /projects/{id}/unlove (auth)",
            "POST /projects/{id}/favorite (auth)",
            "POST /projects/{id}/unfavorite (auth)",
            "POST /projects/{id}/comment (auth)",
            "POST /projects/{id}/comment/{cid}/delete (auth)",
            "POST /projects/{id}/report (auth)",
            "POST /projects/{id}/share (auth)",
            "POST /projects/{id}/unshare (auth)",
            "POST /projects/{id}/view (auth)",
            "PUT /projects/{id} (auth)"
        ],
        "studios": [
            "GET /studios/{id}",
            "GET /studios/{id}/projects",
            "GET /studios/{id}/comments",
            "GET /studios/{id}/managers",
            "GET /studios/{id}/curators",
            "GET /studios/{id}/activity",
            "GET /studios/search?q=",
            "POST /studios/{id}/comment (auth)",
            "POST /studios/{id}/add-project/{pid} (auth)",
            "POST /studios/{id}/remove-project/{pid} (auth)",
            "POST /studios/{id}/invite/{user} (auth)",
            "POST /studios/{id}/accept-invite (auth)",
            "POST /studios/{id}/promote/{user} (auth)",
            "POST /studios/create (auth)"
        ],
        "cloud": [
            "GET /cloud/{id}/logs",
            "GET /cloud/{id}/stats",
            "GET /cloud/{id}/logs-auth (auth)",
            "GET /cloud/ws-info"
        ],
        "forums": [
            "GET /forums/categories",
            "GET /forums/topics/{id}/posts?page=",
            "GET /forums/forums/{id}/topics?page=",
            "GET /forums/posts/{id}/source",
            "GET /forums/ocular/{user}"
        ],
        "messages": [
            "GET /messages (auth)",
            "GET /messages/count (auth)",
            "GET /me (auth)",
            "GET /me/unshared-projects (auth)",
            "GET /me/backpack (auth)",
            "GET /me/classrooms (auth)",
            "GET /me/studios (auth)"
        ],
        "unofficial": [
            "GET /unofficial/scratchdb/user/{user}",
            "GET /unofficial/scratchdb/user/{user}/graph/followers",
            "GET /unofficial/scratchdb/forum/user/{user}",
            "GET /unofficial/scratchdb/forum/user/{user}/graph/posts",
            "GET /unofficial/scratchdb/forum/topic/{id}",
            "GET /unofficial/ocular/user/{user}",
            "GET /unofficial/aviate/user/{user}",
            "GET /unofficial/search/users?q="
        ],
        "assets": [
            "GET /cdn/projects/{id}",
            "GET /cdn/assets/{md5ext}",
            "GET /cdn/thumbnails/{id}",
            "GET /cdn/avatars/{uid}",
            "GET /cdn/studio-thumbnails/{id}",
            "GET /extensions/list"
        ],
        "misc": [
            "GET /news",
            "GET /frontpage/featured-projects",
            "GET /stats/daily",
            "GET /translate?text=&to=",
            "GET /healthy",
            "GET /check-username/{name}",
            "GET /avatar/{user}",
            "GET /project-thumbnail/{id}"
        ],
        "accounts": [
            "POST /accounts/change-password (auth)",
            "GET /accounts/session (auth)"
        ],
        "utils": [
            "GET /utils/user-agent",
            "GET /utils/ping",
            "GET /utils/version",
            "POST /utils/validate-username",
            "GET /utils/endpoints"
        ]
    })))
}
