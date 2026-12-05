use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    routing::get,
    Json, Router,
};
use serde_json::json;

use crate::error::ApiResult;
use crate::models::PageQuery;
use crate::state::AppState;
use crate::routes::util::{cached_get, validate_segment};

// static category list
async fn categories() -> Json<serde_json::Value> {
    Json(json!([
        { "id": 4, "name": "Making Scratch Projects" },
        { "id": 5, "name": "About Scratch" },
        { "id": 1, "name": "Suggestions" },
        { "id": 3, "name": "Bugs and Glitches" },
        { "id": 2, "name": "Questions about Scratch" },
        { "id": 6, "name": "Project Help" },
        { "id": 7, "name": "Collaboration" },
        { "id": 8, "name": "Requests" },
        { "id": 9, "name": "Show and Tell" },
        { "id": 31, "name": "Advanced Topics" },
        { "id": 10, "name": "Connecting to the Physical World" },
        { "id": 11, "name": "Developing Scratch Extensions" },
        { "id": 48, "name": "Open Source Projects" }
    ]))
}

// discuss-api passthrough
async fn topic_posts(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let page = q.page.unwrap_or(1);
    let url = format!("https://scratch.mit.edu/discuss-api/topic/{id}/posts/?page={page}");
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

async fn forum_topics(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let page = q.page.unwrap_or(1);
    let url = format!("https://scratch.mit.edu/discuss-api/forum/{id}/topics/?page={page}");
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

async fn post_source(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let url = format!("https://scratch.mit.edu/discuss-api/post/{id}/source");
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

async fn ocular_user(
    State(state): State<Arc<AppState>>,
    Path(user): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    validate_segment(&user)?;
    let url = format!("https://my-ocular.jeffalo.net/api/user/{user}");
    let data = cached_get(&state, &url).await?;
    Ok(Json(data))
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/forums/categories", get(categories))
        .route("/forums/topics/{id}/posts", get(topic_posts))
        .route("/forums/forums/{id}/topics", get(forum_topics))
        .route("/forums/posts/{id}/source", get(post_source))
        .route("/forums/ocular/{user}", get(ocular_user))
}
