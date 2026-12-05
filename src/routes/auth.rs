use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::{Json, Router};
use serde_json::json;
use std::sync::Arc;

use crate::error::{ApiError, ApiResult};
use crate::models::{LoginReq, LoginRes};
use crate::routes::util::auth_from_headers;
use crate::state::{AppState, Session};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/auth/login", axum::routing::post(login))
        .route("/auth/logout", axum::routing::post(logout))
        .route("/auth/session", axum::routing::get(session_info))
}

async fn login(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<LoginReq>,
) -> ApiResult<Json<LoginRes>> {
    // keyed on x-forwarded-for; deploy behind a proxy that sets it
    let key = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("anon")
        .to_string();
    if !state.login_limiter.check(&key) {
        return Err(ApiError::RateLimited);
    }
    if req.username.len() > 64 || req.password.len() > 256 || req.username.is_empty() {
        return Err(ApiError::BadRequest("invalid credentials shape".into()));
    }

    let body = json!({
        "username": req.username,
        "password": req.password,
        "useMessages": true,
    });

    // scratch returns 302 to /login_retry/ on failure; redirects must not be followed
    let login_client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| ApiError::Upstream(e.to_string()))?;

    // step 1: fetch a real csrf token; scratch rejects logins that present a dummy one
    let mut csrf = String::new();
    let csrf_resp = login_client
        .get("https://scratch.mit.edu/csrf_token/")
        .send()
        .await
        .map_err(|e| ApiError::Upstream(e.to_string()))?;
    for value in csrf_resp.headers().get_all("set-cookie").iter() {
        if let Ok(s) = value.to_str() {
            if s.starts_with("scratchcsrftoken=") {
                csrf = s
                    .trim_start_matches("scratchcsrftoken=")
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .to_string();
            }
        }
    }
    if csrf.is_empty() {
        return Err(ApiError::Upstream("csrf_token fetch: no cookie".into()));
    }

    let resp = login_client
        .post("https://scratch.mit.edu/login/")
        .header("x-csrftoken", &csrf)
        .header("cookie", format!("scratchcsrftoken={csrf}"))
        .header("referer", "https://scratch.mit.edu/login/")
        .header("origin", "https://scratch.mit.edu")
        .header("accept", "application/json, text/plain, */*")
        .header("x-requested-with", "XMLHttpRequest")
        .json(&body)
        .send()
        .await
        .map_err(|e| ApiError::Upstream(e.to_string()))?;

    // cookies must be read before the body consumes the response
    let mut session_id = String::new();
    for value in resp.headers().get_all("set-cookie").iter() {
        if let Ok(s) = value.to_str() {
            if s.starts_with("scratchcsrftoken=") {
                let v = s
                    .trim_start_matches("scratchcsrftoken=")
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .to_string();
                if !v.is_empty() {
                    csrf = v;
                }
            }
            if s.starts_with("scratchsessionsid=") {
                session_id = s
                    .trim_start_matches("scratchsessionsid=")
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .to_string();
            }
        }
    }

    // redirect means rejected credentials
    if resp.status().is_redirection() || !resp.status().is_success() {
        return Err(ApiError::Unauthorized);
    }

    let text = resp
        .text()
        .await
        .map_err(|e| ApiError::Upstream(e.to_string()))?;

    if text.contains("\"success\":0") {
        return Err(ApiError::Unauthorized);
    }

    let arr: Vec<serde_json::Value> =
        serde_json::from_str(&text).map_err(|e| ApiError::Upstream(format!("login parse: {e}")))?;
    let first = arr.first().ok_or(ApiError::Unauthorized)?;

    let user_id = first
        .get("id")
        .and_then(|v| v.as_i64())
        .ok_or_else(|| ApiError::Upstream("login: missing id".into()))?;
    let username = first
        .get("username")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let token = first
        .get("token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    if token.is_empty() || session_id.is_empty() {
        return Err(ApiError::Unauthorized);
    }

    // session cap; expired entries are swept first
    if state.sessions.len() >= 5_000 {
        let ttl = std::time::Duration::from_secs(12 * 3600);
        state.sessions.retain(|_, s| s.created.elapsed() < ttl);
        if state.sessions.len() >= 5_000 {
            return Err(ApiError::RateLimited);
        }
    }

    let api_token = uuid::Uuid::new_v4().to_string();
    state.sessions.insert(
        api_token.clone(),
        Session {
            username: username.clone(),
            token: token.clone(),
            csrf,
            session_id,
            created: std::time::Instant::now(),
        },
    );

    Ok(Json(LoginRes {
        api_token,
        username,
        user_id,
        scratch_token: token,
    }))
}

async fn logout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<impl IntoResponse> {
    let token = headers
        .get("x-api-token")
        .and_then(|v| v.to_str().ok())
        .ok_or(ApiError::Unauthorized)?;
    state.sessions.remove(token);
    Ok((StatusCode::OK, Json(json!({"ok": true}))))
}

async fn session_info(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<serde_json::Value>> {
    let token = headers
        .get("x-api-token")
        .and_then(|v| v.to_str().ok())
        .ok_or(ApiError::Unauthorized)?;
    let (_, auth) = auth_from_headers(&state, &headers)?;
    let entry = state.sessions.get(token).ok_or(ApiError::Unauthorized)?;
    let elapsed = entry.created.elapsed().as_secs();
    Ok(Json(json!({
        "username": auth.username,
        "elapsed_secs": elapsed,
    })))
}
