use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, post, put},
    Json, Router,
};

use crate::{
    client::API_BASE,
    error::ApiResult,
    models::{CommentReq, PageQuery, ProjectUpdateReq},
    routes::util::auth_from_headers,
    state::AppState,
};
use serde::Deserialize;
use serde_json::json;
use crate::routes::util::cached_get;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        // public
        .route("/projects/{id}", get(get_project))
        .route("/projects/{id}/remixes", get(list_remixes))
        .route("/projects/{id}/studios", get(list_studios))
        .route("/projects/{id}/comments", get(list_comments))
        .route(
            "/projects/{id}/comment-replies/{cid}",
            get(list_comment_replies),
        )
        .route("/projects/{id}/visibility", get(get_visibility))
        .route("/projects/search", get(search_projects))
        .route("/projects/explore", get(explore_projects))
        .route("/project-json/{id}", get(get_project_json))
        // authed
        .route("/me/projects", get(me_projects))
        .route("/projects/{id}/love", post(love))
        .route("/projects/{id}/unlove", post(unlove))
        .route("/projects/{id}/favorite", post(favorite))
        .route("/projects/{id}/unfavorite", post(unfavorite))
        .route("/projects/{id}/comment", post(post_comment))
        .route(
            "/projects/{id}/comment/{cid}/delete",
            post(delete_comment),
        )
        .route("/projects/{id}/report", post(report_project))
        .route("/projects/{id}/share", post(share))
        .route("/projects/{id}/unshare", post(unshare))
        .route("/projects/{id}/view", post(view_project))
        .route("/projects/{id}", put(update_project))
        .route("/projects/{id}/trash", post(trash_project))
        .route("/projects/{id}/restore", post(restore_project))
}

// scratch "deletion" moves a project to trash by writing visibility=trshbyusr
// through the site-api model endpoint.
async fn trash_project(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    set_project_visibility(&state, &headers, id, "trshbyusr").await
}

async fn restore_project(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    set_project_visibility(&state, &headers, id, "visible").await
}

async fn set_project_visibility(
    state: &Arc<AppState>,
    headers: &HeaderMap,
    id: i64,
    visibility: &str,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(state, headers)?;
    let url = format!("{}/site-api/projects/all/{id}/", crate::client::SITE_BASE);
    crate::routes::util::egress_wait(state, &url).await;
    let body = json!({"visibility": visibility});
    let v = state
        .public
        .put_json::<serde_json::Value>(&url, &body, Some(&auth))
        .await?;
    Ok(Json(v))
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

async fn get_project(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let url = format!("{API_BASE}/projects/{id}");
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn list_remixes(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let url = format!("{API_BASE}/projects/{id}/remixes/{}", page_q(&q));
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn list_studios(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let url = format!("{API_BASE}/projects/{id}/studios/{}", page_q(&q));
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn list_comments(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let url = format!("{API_BASE}/projects/{id}/comments/{}", page_q(&q));
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn list_comment_replies(
    State(state): State<Arc<AppState>>,
    Path((id, cid)): Path<(i64, i64)>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let url = format!(
        "{API_BASE}/projects/{id}/comments/{cid}/replies{}",
        page_q(&q)
    );
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn get_visibility(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let url = format!("{API_BASE}/projects/{id}/visibility");
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
struct SearchProjectsQuery {
    q: String,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    offset: Option<i64>,
    #[serde(default)]
    limit: Option<i64>,
}

async fn search_projects(
    State(state): State<Arc<AppState>>,
    Query(q): Query<SearchProjectsQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut url = format!("{API_BASE}/search/projects?q={}", crate::routes::util::url_encode(&q.q));
    if let Some(m) = &q.mode {
        url.push_str(&format!("&mode={}", crate::routes::util::url_encode(m)));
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

#[derive(Deserialize)]
struct ExploreQuery {
    #[serde(default = "default_mode")]
    mode: String,
    #[serde(default = "default_q")]
    q: String,
    #[serde(default)]
    offset: Option<i64>,
    #[serde(default)]
    limit: Option<i64>,
}

fn default_mode() -> String {
    "trending".to_string()
}

fn default_q() -> String {
    "*".to_string()
}

async fn explore_projects(
    State(state): State<Arc<AppState>>,
    Query(q): Query<ExploreQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut url = format!(
        "{API_BASE}/explore/projects?mode={}&q={}",
        crate::routes::util::url_encode(&q.mode),
        crate::routes::util::url_encode(&q.q)
    );
    if let Some(l) = q.limit {
        url.push_str(&format!("&limit={l}"));
    }
    if let Some(o) = q.offset {
        url.push_str(&format!("&offset={o}"));
    }
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn get_project_json(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let meta_url = format!("{API_BASE}/projects/{id}");
    let meta: serde_json::Value = state.public.get_json(&meta_url, None).await?;
    let token = meta
        .get("project_token")
        .and_then(|v| v.as_str())
        .ok_or(crate::error::ApiError::NotFound)?;
    let url = format!("https://projects.scratch.mit.edu/{id}?token={token}");
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn me_projects(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let (username, _) = auth_from_headers(&state, &headers)?;
    let offset = q.offset.unwrap_or(0);
    let limit = q.limit.unwrap_or(20);
    let url = format!("{API_BASE}/users/{username}/projects/?offset={offset}&limit={limit}");
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn love(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let (username, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{API_BASE}/projects/{id}/loves/user/{username}");
    crate::routes::util::egress_wait(&state, &url).await;
    let v = state
        .public
        .post_json::<serde_json::Value>(&url, &json!({}), Some(&auth))
        .await?;
    Ok(Json(v))
}

async fn unlove(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let (username, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{API_BASE}/projects/{id}/loves/user/{username}");
    crate::routes::util::egress_wait(&state, &url).await;
    state.public.delete(&url, Some(&auth)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn favorite(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let (username, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{API_BASE}/projects/{id}/favorites/user/{username}");
    crate::routes::util::egress_wait(&state, &url).await;
    let v = state
        .public
        .post_json::<serde_json::Value>(&url, &json!({}), Some(&auth))
        .await?;
    Ok(Json(v))
}

async fn unfavorite(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let (username, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{API_BASE}/projects/{id}/favorites/user/{username}");
    crate::routes::util::egress_wait(&state, &url).await;
    state.public.delete(&url, Some(&auth)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn post_comment(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<CommentReq>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{API_BASE}/proxy/comments/project/{id}");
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

async fn delete_comment(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, cid)): Path<(i64, i64)>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{API_BASE}/proxy/comments/project/{id}/comment/{cid}");
    crate::routes::util::egress_wait(&state, &url).await;
    state.public.delete(&url, Some(&auth)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn report_project(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(body): Json<serde_json::Value>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{API_BASE}/proxy/projects/{id}/report");
    crate::routes::util::egress_wait(&state, &url).await;
    let v = state
        .public
        .post_json::<serde_json::Value>(&url, &body, Some(&auth))
        .await?;
    Ok(Json(v))
}

async fn share(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{API_BASE}/proxy/projects/{id}/share");
    crate::routes::util::egress_wait(&state, &url).await;
    let v = state
        .public
        .put_json::<serde_json::Value>(&url, &json!({}), Some(&auth))
        .await?;
    Ok(Json(v))
}

async fn unshare(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{API_BASE}/proxy/projects/{id}/unshare");
    crate::routes::util::egress_wait(&state, &url).await;
    let v = state
        .public
        .put_json::<serde_json::Value>(&url, &json!({}), Some(&auth))
        .await?;
    Ok(Json(v))
}

async fn view_project(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let (username, auth) = auth_from_headers(&state, &headers)?;
    let url = format!("{API_BASE}/users/{username}/projects/{id}/views");
    crate::routes::util::egress_wait(&state, &url).await;
    let v = state
        .public
        .post_json::<serde_json::Value>(&url, &json!({}), Some(&auth))
        .await?;
    Ok(Json(v))
}

async fn update_project(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<ProjectUpdateReq>,
) -> ApiResult<Json<serde_json::Value>> {
    let (_, auth) = auth_from_headers(&state, &headers)?;
    // only present fields are forwarded
    let mut body = serde_json::Map::new();
    if let Some(v) = req.title {
        body.insert("title".to_string(), json!(v));
    }
    if let Some(v) = req.description {
        body.insert("description".to_string(), json!(v));
    }
    if let Some(v) = req.instructions {
        body.insert("instructions".to_string(), json!(v));
    }
    if let Some(v) = req.visibility {
        body.insert("visibility".to_string(), json!(v));
    }
    if let Some(v) = req.comments_allowed {
        body.insert("comments_allowed".to_string(), json!(v));
    }
    let url = format!("{API_BASE}/projects/{id}/");
    crate::routes::util::egress_wait(&state, &url).await;
    let v = state
        .public
        .put_json::<serde_json::Value>(&url, &serde_json::Value::Object(body), Some(&auth))
        .await?;
    Ok(Json(v))
}
