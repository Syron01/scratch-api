
use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    routing::get,
    Json, Router,
};
use serde::Deserialize;

use crate::{error::ApiResult, state::AppState};
use crate::routes::util::{cached_get, validate_segment};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        // scratchdb v3
        .route("/unofficial/scratchdb/user/{user}", get(scratchdb_user))
        .route(
            "/unofficial/scratchdb/user/{user}/graph/followers",
            get(scratchdb_user_followers),
        )
        .route(
            "/unofficial/scratchdb/forum/user/{user}",
            get(scratchdb_forum_user),
        )
        .route(
            "/unofficial/scratchdb/forum/user/{user}/graph/posts",
            get(scratchdb_forum_user_posts),
        )
        .route(
            "/unofficial/scratchdb/forum/topic/{id}",
            get(scratchdb_forum_topic),
        )
        // ocular (my-ocular.jeffalo.net)
        .route("/unofficial/ocular/user/{user}", get(ocular_user))
        // aviate
        .route("/unofficial/aviate/user/{user}", get(aviate_user))
        // user search
        .route("/unofficial/search/users", get(search_users))
}

async fn scratchdb_user(
    State(state): State<Arc<AppState>>,
    Path(user): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    validate_segment(&user)?;
    let url = format!("https://scratchdb.lefty.one/v3/user/info/{user}");
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn scratchdb_user_followers(
    State(state): State<Arc<AppState>>,
    Path(user): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    validate_segment(&user)?;
    let url = format!("https://scratchdb.lefty.one/v3/user/graph/{user}/followers");
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn scratchdb_forum_user(
    State(state): State<Arc<AppState>>,
    Path(user): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    validate_segment(&user)?;
    let url = format!("https://scratchdb.lefty.one/v3/forum/user/info/{user}");
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn scratchdb_forum_user_posts(
    State(state): State<Arc<AppState>>,
    Path(user): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    validate_segment(&user)?;
    let url = format!("https://scratchdb.lefty.one/v3/forum/user/graph/{user}/posts");
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn scratchdb_forum_topic(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let url = format!("https://scratchdb.lefty.one/v3/forum/topic/info/{id}");
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn ocular_user(
    State(state): State<Arc<AppState>>,
    Path(user): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    validate_segment(&user)?;
    let url = format!("https://my-ocular.jeffalo.net/api/user/{user}");
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

async fn aviate_user(
    State(state): State<Arc<AppState>>,
    Path(user): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    // aviate host
    validate_segment(&user)?;
    let url = format!("https://aviate.scratchtools.app/api/user/{user}");
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
struct SearchUsersQuery {
    q: String,
    limit: Option<i64>,
    offset: Option<i64>,
}

async fn search_users(
    State(state): State<Arc<AppState>>,
    Query(q): Query<SearchUsersQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    // undocumented upstream endpoint
    let mut url = format!(
        "https://api.scratch.mit.edu/search/users?q={}&limit={}",
        crate::routes::util::url_encode(&q.q),
        q.limit.unwrap_or(20)
    );
    if let Some(offset) = q.offset {
        url.push_str(&format!("&offset={offset}"));
    }
    let v = cached_get(&state, &url).await?;
    Ok(Json(v))
}
