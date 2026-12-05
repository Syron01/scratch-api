use std::sync::Arc;

use axum::http::HeaderMap;

use crate::client::Auth;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

/// Upstream GET with TTL cache, in-flight coalescing and the egress bucket.
pub async fn cached_get(
    state: &Arc<AppState>,
    url: &str,
) -> ApiResult<serde_json::Value> {
    if let Some(v) = state.cache.get(url) {
        return Ok(v);
    }

    let (is_leader, rx) = state.inflight.begin(url);
    if !is_leader {
        // follow the in-flight leader
        if let Some(mut rx) = rx {
            match tokio::time::timeout(std::time::Duration::from_secs(15), rx.recv()).await {
                Ok(Ok(Some(v))) => return Ok(v),
                Ok(Ok(None)) => return Err(ApiError::Upstream("upstream error".into())),
                _ => {
                    // leader failed; fetch directly
                }
            }
        }
    }

    let result = fetch_upstream(state, url).await;

    match &result {
        Ok(v) => {
            state
                .cache
                .insert(url.to_string(), v.clone(), crate::client::cache_ttl(url));
            state.inflight.complete(url, Some(v.clone()));
        }
        Err(_) => {
            state.inflight.complete(url, None);
        }
    }
    result
}

/// Authenticated upstream GET. Not cached; still rate-limited at the bucket.
pub async fn authed_get(
    state: &Arc<AppState>,
    url: &str,
    auth: &crate::client::Auth,
) -> ApiResult<serde_json::Value> {
    let class = crate::state::EgressLimiter::classify(url);
    state.egress.take(class).await;
    state.public.get_json(url, Some(auth)).await
}

/// Take one egress token before a mutation request.
pub async fn egress_wait(state: &Arc<AppState>, url: &str) {
    let class = crate::state::EgressLimiter::classify(url);
    state.egress.take(class).await;
}

async fn fetch_upstream(
    state: &Arc<AppState>,
    url: &str,
) -> ApiResult<serde_json::Value> {
    let class = crate::state::EgressLimiter::classify(url);
    state.egress.take(class).await;
    state.public.get_json(url, None).await
}

/// Percent-encode a value for use in an upstream query string.
pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Validate a path segment: alphanumerics, underscore, hyphen, dot. Rejects ".." and empty strings.
pub fn validate_segment(s: &str) -> ApiResult<()> {
    if s.is_empty()
        || s.len() > 64
        || s.contains("..")
        || !s
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
    {
        return Err(ApiError::BadRequest("invalid path segment".into()));
    }
    Ok(())
}

pub fn auth_from_headers(
    state: &Arc<AppState>,
    headers: &HeaderMap,
) -> ApiResult<(String, Auth)> {
    let token = headers
        .get("x-api-token")
        .and_then(|v| v.to_str().ok())
        .ok_or(ApiError::Unauthorized)?;

    // lazy expiry sweep
    const SESSION_TTL: std::time::Duration = std::time::Duration::from_secs(12 * 3600);
    if let Some(entry) = state.sessions.get(token) {
        if entry.created.elapsed() > SESSION_TTL {
            drop(entry);
            state.sessions.remove(token);
            return Err(ApiError::Unauthorized);
        }
    }
    let entry = state.sessions.get(token).ok_or(ApiError::Unauthorized)?;
    let s = entry.value();

    if !state.api_limiter.check(token) {
        return Err(ApiError::RateLimited);
    }

    let username = s.username.clone();
    let auth = Auth {
        username: username.clone(),
        token: s.token.clone(),
        csrf: s.csrf.clone(),
        session_id: s.session_id.clone(),
    };
    Ok((username, auth))
}
