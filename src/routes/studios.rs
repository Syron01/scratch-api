use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, post},
    Json, Router,
};

use crate::{
    client::{API_BASE, SITE_BASE},
    error::ApiResult,
    models::{CommentReq, PageQuery},
    routes::util::auth_from_headers,
    state::AppState,
};
use serde::Deserialize;
use serde_json::json;
use crate::routes::util::cached_get;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        // public
        .route("/studios/{id}", get(get_studio))
        .route("/studios/{id}/projects", get(list_projects))
        .route("/studios/{id}/comments", get(list_comments))
        .route(
            "/studios/{id}/comment-replies/{cid}",
            get(list_comment_replies),
        )
        .route("/studios/{id}/managers", get(list_managers))
        .route("/studios/{id}/curators", get(list_curators))
        .route("/studios/{id}/activity", get(list_activity))
        .route("/studios/search", get(search_studios))
        // authed
        .route("/studios/{id}/comment", post(post_comment))
        .route("/studios/{id}/add-project/{pid}", post(add_project))
        .route("/studios/{id}/remove-project/{pid}", post(remove_project))
        .route("/studios/{id}/invite/{user}", post(invite_user))
        .route("/studios/{id}/accept-invite", post(accept_invite))
        .route("/studios/{id}/promote/{user}", post(promote_user))
        .route("/studios/{id}/remove-curator/{user}", post(remove_curator))
        .route("/studios/{id}/open-comments", post(open_comments))
        .route("/studios/{id}/close-comments", post(close_comments))
        .route("/studios/create", post(create_studio))
}

fn page_q(q: &PageQuery) -> String {
    let mut s = String::new();
    if let Some(o) = q.offset {
        if !s.is_empty() {
            s.push('&');
        }
        s.push_str(&format!("offset={o}"));
    }
    if let Some(l) = q.limit {
        if !s.is_empty() {
            s.push('&');
        }
        s.push_str(&format!("limit={l}"));
    }
    if let Some(p) = q.page {
        if !s.is_empty() {
            s.push('&');
        }
        s.push_str(&format!("page={p}"));
    }
    if s.is_empty() {
        s
    } else {
        format!("?{s}")
    }
}

async fn get_studio(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let url = format!("{API_BASE}/studios/{id}");
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn list_projects(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let url = format!("{API_BASE}/studios/{id}/projects/{}", page_q(&q));
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn list_comments(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let url = format!("{API_BASE}/studios/{id}/comments/{}", page_q(&q));
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn list_comment_replies(
    State(state): State<Arc<AppState>>,
    Path((id, cid)): Path<(i64, i64)>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let url = format!(
        "{API_BASE}/studios/{id}/comments/{cid}/replies{}",
        page_q(&q)
    );
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn list_managers(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let url = format!("{API_BASE}/studios/{id}/managers/{}", page_q(&q));
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn list_curators(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let url = format!("{API_BASE}/studios/{id}/curators/{}", page_q(&q));
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn list_activity(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let url = format!("{API_BASE}/studios/{id}/activity/{}", page_q(&q));
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
struct SearchStudiosQuery {
    q: String,
    mode: Option<String>,
    offset: Option<i64>,
    limit: Option<i64>,
}

async fn search_studios(
    State(state): State<Arc<AppState>>,
    Query(q): Query<SearchStudiosQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut url = format!("{API_BASE}/search/studios?q={}", crate::routes::util::url_encode(&q.q));
    if let Some(m) = &q.mode {
        url.push_str(&format!("&mode={m}"));
    }
    if let Some(l) = q.limit {
        url.push_str(&format!("&limit={l}"));
    }
    if let Some(o) = q.offset {
        url.push_str(&format!("&offset={o}"));
    }
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn post_comment(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<CommentReq>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{API_BASE}/proxy/comments/studio/{id}");
    crate::routes::util::egress_wait(&state, &url).await;
    let body = json!({
        "content": req.content,
        "parent_id": req.parent_id.map(|v| v.to_string()).unwrap_or_default(),
        "commentee_id": req.commentee_id.map(|v| v.to_string()).unwrap_or_default(),
    });
    let v = state
        .public
        .post_json::<serde_json::Value>(&url, &body, Some(&auth))
        .await?;
    Ok(Json(v))
}

async fn add_project(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, pid)): Path<(i64, i64)>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{API_BASE}/studios/{id}/project/{pid}");
    crate::routes::util::egress_wait(&state, &url).await;
    let v = state
        .public
        .post_json::<serde_json::Value>(&url, &json!({}), Some(&auth))
        .await?;
    Ok(Json(v))
}

async fn remove_project(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, pid)): Path<(i64, i64)>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{API_BASE}/studios/{id}/project/{pid}");
    crate::routes::util::egress_wait(&state, &url).await;
    state.public.delete(&url, Some(&auth)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn invite_user(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, user)): Path<(i64, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{API_BASE}/studios/{id}/invite/{user}");
    crate::routes::util::egress_wait(&state, &url).await;
    crate::routes::util::egress_wait(&state, &url).await;
    let v = state
        .public
        .put_json::<serde_json::Value>(&url, &json!({}), Some(&auth))
        .await?;
    Ok(Json(v))
}

async fn accept_invite(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let (username, auth) = auth_from_headers(&state, &headers)?;
    let url = format!(
        "{SITE_BASE}/site-api/users/curators-in/{id}/accept_invite/?usernames={username}"
    );
    crate::routes::util::egress_wait(&state, &url).await;
    let v = state
        .public
        .put_json::<serde_json::Value>(&url, &json!({}), Some(&auth))
        .await?;
    Ok(Json(v))
}

async fn promote_user(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, user)): Path<(i64, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(&state, &headers)?;
    let url = format!(
        "{SITE_BASE}/site-api/users/managers-in/{id}/promote/?usernames={user}"
    );
    crate::routes::util::egress_wait(&state, &url).await;
    let v = state
        .public
        .put_json::<serde_json::Value>(&url, &json!({}), Some(&auth))
        .await?;
    Ok(Json(v))
}

async fn remove_curator(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, user)): Path<(i64, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(&state, &headers)?;
    // site-api PUT
    let url = format!(
        "{SITE_BASE}/site-api/users/curators-in/{id}/remove/?usernames={user}"
    );
    crate::routes::util::egress_wait(&state, &url).await;
    let v = state
        .public
        .put_json::<serde_json::Value>(&url, &json!({}), Some(&auth))
        .await?;
    Ok(Json(v))
}

async fn open_comments(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(&state, &headers)?;
    // undocumented upstream endpoint
    let url = format!("{SITE_BASE}/site-api/galleries/{id}/mark-comments-open/");
    crate::routes::util::egress_wait(&state, &url).await;
    crate::routes::util::egress_wait(&state, &url).await;
    let v = state
        .public
        .put_json::<serde_json::Value>(&url, &json!({}), Some(&auth))
        .await?;
    Ok(Json(v))
}

async fn close_comments(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(&state, &headers)?;
    // undocumented upstream endpoint
    let url = format!("{SITE_BASE}/site-api/galleries/{id}/mark-comments-closed/");
    crate::routes::util::egress_wait(&state, &url).await;
    crate::routes::util::egress_wait(&state, &url).await;
    let v = state
        .public
        .put_json::<serde_json::Value>(&url, &json!({}), Some(&auth))
        .await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
struct CreateStudioReq {
    title: String,
    description: Option<String>,
}

async fn create_studio(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<CreateStudioReq>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(&state, &headers)?;
    // undocumented upstream endpoint
    let url = format!("{SITE_BASE}/site-api/galleries/create/");
    crate::routes::util::egress_wait(&state, &url).await;
    let body = json!({
        "title": req.title,
        "description": req.description.unwrap_or_default(),
    });
    let v = state
        .public
        .post_json::<serde_json::Value>(&url, &body, Some(&auth))
        .await?;
    Ok(Json(v))
}
