use serde::de::DeserializeOwned;
use serde_json::Value;
use std::time::Duration;

use crate::error::{ApiError, ApiResult};

pub const API_BASE: &str = "https://api.scratch.mit.edu";
pub const SITE_BASE: &str = "https://scratch.mit.edu";

#[derive(Clone)]
pub struct ScratchClient {
    pub http: reqwest::Client,
}

impl ScratchClient {
    pub fn new(http: reqwest::Client) -> Self {
        Self { http }
    }

    fn build(&self, req: reqwest::RequestBuilder, auth: Option<&Auth>) -> reqwest::RequestBuilder {
        if let Some(a) = auth {
            req.header(
                "cookie",
                format!(
                    "scratchcsrftoken={}; scratchsessionsid={}",
                    a.csrf, a.session_id
                ),
            )
            .header("x-csrftoken", &a.csrf)
            .header("x-token", &a.token)
            .header("referer", SITE_BASE)
            .header("origin", SITE_BASE)
        } else {
            req
        }
    }

    pub async fn get_json<T: DeserializeOwned>(
        &self,
        url: &str,
        auth: Option<&Auth>,
    ) -> ApiResult<T> {
        let req = self.build(self.http.get(url), auth);
        let res = req.send().await.map_err(|e| ApiError::Upstream(e.to_string()))?;
        if res.status().as_u16() == 404 {
            return Err(ApiError::NotFound);
        }
        if res.status().as_u16() == 401 || res.status().as_u16() == 403 {
            return Err(ApiError::Unauthorized);
        }
        if res.status().as_u16() == 429 {
            return Err(ApiError::RateLimited);
        }
        if !res.status().is_success() {
            return Err(ApiError::Upstream(format!(
                "{} -> {}",
                url.split('?').next().unwrap_or(url),
                res.status()
            )));
        }
        res.json().await.map_err(|e| ApiError::Upstream(e.to_string()))
    }

    pub async fn post_json<T: DeserializeOwned>(
        &self,
        url: &str,
        body: &Value,
        auth: Option<&Auth>,
    ) -> ApiResult<T> {
        let req = self.build(self.http.post(url), auth).json(body);
        let res = req.send().await.map_err(|e| ApiError::Upstream(e.to_string()))?;
        self.decode(res, url).await
    }

    pub async fn put_json<T: DeserializeOwned>(
        &self,
        url: &str,
        body: &Value,
        auth: Option<&Auth>,
    ) -> ApiResult<T> {
        let req = self.build(self.http.put(url), auth).json(body);
        let res = req.send().await.map_err(|e| ApiError::Upstream(e.to_string()))?;
        self.decode(res, url).await
    }

    pub async fn delete(&self, url: &str, auth: Option<&Auth>) -> ApiResult<()> {
        let req = self.build(self.http.delete(url), auth);
        let res = req.send().await.map_err(|e| ApiError::Upstream(e.to_string()))?;
        if res.status().is_success() {
            Ok(())
        } else if res.status().as_u16() == 401 || res.status().as_u16() == 403 {
            Err(ApiError::Unauthorized)
        } else if res.status().as_u16() == 429 {
            Err(ApiError::RateLimited)
        } else {
            Err(ApiError::Upstream(format!(
                "{} -> {}",
                url.split('?').next().unwrap_or(url),
                res.status()
            )))
        }
    }

    pub async fn get_text(&self, url: &str) -> ApiResult<String> {
        let res = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| ApiError::Upstream(e.to_string()))?;
        if !res.status().is_success() {
            return Err(ApiError::Upstream(format!(
                "{} -> {}",
                url.split('?').next().unwrap_or(url),
                res.status()
            )));
        }
        res.text().await.map_err(|e| ApiError::Upstream(e.to_string()))
    }

    async fn decode<T: DeserializeOwned>(&self, res: reqwest::Response, url: &str) -> ApiResult<T> {
        if res.status().as_u16() == 404 {
            return Err(ApiError::NotFound);
        }
        if res.status().as_u16() == 401 || res.status().as_u16() == 403 {
            return Err(ApiError::Unauthorized);
        }
        if res.status().as_u16() == 429 {
            return Err(ApiError::RateLimited);
        }
        if !res.status().is_success() {
            return Err(ApiError::Upstream(format!(
                "{} -> {}",
                url.split('?').next().unwrap_or(url),
                res.status()
            )));
        }
        res.json().await.map_err(|e| ApiError::Upstream(e.to_string()))
    }
}

#[derive(Clone)]
pub struct Auth {
    pub username: String,
    pub token: String,
    pub csrf: String,
    pub session_id: String,
}

/// TTL classification for cached GETs.
pub fn cache_ttl(url: &str) -> Duration {
    if url.contains("/users/") && !url.contains("/messages") {
        Duration::from_secs(300) // profiles: 5 min
    } else if url.contains("/projects/") && !url.contains("comments") {
        Duration::from_secs(120) // project meta: 2 min
    } else if url.contains("comments") || url.contains("/messages") {
        Duration::from_secs(15) // volatile
    } else if url.contains("/search/") || url.contains("/explore/") {
        Duration::from_secs(60)
    } else if url.contains("/news") || url.contains("featured") {
        Duration::from_secs(300)
    } else {
        Duration::from_secs(45)
    }
}
