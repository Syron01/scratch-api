use dashmap::DashMap;
use std::time::{Duration, Instant};

use crate::cache::{Cache, InFlight};
use crate::client::ScratchClient;

/// Cached session: scratch session token + csrf + username.
pub struct Session {
    pub username: String,
    pub token: String,
    pub csrf: String,
    pub session_id: String,
    pub created: Instant,
}

/// Simple per-key fixed-window rate limiter.
pub struct RateLimiter {
    hits: DashMap<String, (u32, Instant)>,
    pub max: u32,
    pub window: Duration,
}

impl RateLimiter {
    pub fn new(max: u32, window_secs: u64) -> Self {
        Self {
            hits: DashMap::new(),
            max,
            window: Duration::from_secs(window_secs),
        }
    }

    /// Returns true if allowed, false if rate limited.
    pub fn check(&self, key: &str) -> bool {
        if self.hits.len() > 10_000 {
            self.hits.retain(|_, (_, t)| t.elapsed() < self.window);
            if self.hits.len() > 10_000 {
                return false;
            }
        }
        let now = Instant::now();
        let mut entry = self.hits.entry(key.to_string()).or_insert((0, now));
        if now.duration_since(entry.1) > self.window {
            *entry = (1, now);
            return true;
        }
        if entry.0 >= self.max {
            return false;
        }
        entry.0 += 1;
        true
    }
}

/// Token-bucket rate limiter for upstream requests.
pub struct EgressLimiter {
    state: DashMap<&'static str, (f64, Instant)>,
}

impl EgressLimiter {
    pub fn new() -> Self {
        Self {
            state: DashMap::new(),
        }
    }

    /// host-class rates: (capacity, refill per sec)
    fn rate(host_class: &'static str) -> (f64, f64) {
        match host_class {
            // api.scratch.mit.edu
            "api" => (10.0, 8.0),
            // site-api endpoints
            "site" => (5.0, 3.0),
            // cdn hosts
            "cdn" => (20.0, 15.0),
            // third-party hosts
            "thirdparty" => (2.0, 1.5),
            _ => (5.0, 4.0),
        }
    }

    pub fn classify(url: &str) -> &'static str {
        if url.contains("api.scratch.mit.edu") || url.contains("clouddata.scratch.mit.edu") {
            "api"
        } else if url.contains("scratch.mit.edu") {
            if url.contains("cdn") || url.contains("assets") || url.contains("projects.scratch") {
                "cdn"
            } else {
                "site"
            }
        } else {
            "thirdparty"
        }
    }

    /// Try to take one token. Returns seconds to wait if empty.
    pub fn try_take(&self, host_class: &'static str) -> Result<(), f64> {
        let (cap, refill) = Self::rate(host_class);
        let now = Instant::now();
        let mut entry = self
            .state
            .entry(host_class)
            .or_insert((cap, now));
        let (tokens, at) = entry.value_mut();
        let elapsed = now.duration_since(*at).as_secs_f64();
        *tokens = (*tokens + elapsed * refill).min(cap);
        *at = now;
        if *tokens >= 1.0 {
            *tokens -= 1.0;
            Ok(())
        } else {
            Err((1.0 - *tokens) / refill)
        }
    }

    /// Async wait until a token is available.
    pub async fn take(&self, host_class: &'static str) {
        loop {
            match self.try_take(host_class) {
                Ok(()) => return,
                Err(wait) => {
                    tokio::time::sleep(Duration::from_secs_f64(wait.min(2.0))).await;
                }
            }
        }
    }
}

pub struct AppState {
    pub http: reqwest::Client,
    /// api-token -> session
    pub sessions: DashMap<String, Session>,
    pub public: ScratchClient,
    pub login_limiter: RateLimiter,
    pub api_limiter: RateLimiter,
    pub public_limiter: RateLimiter,
    pub egress: EgressLimiter,
    pub cache: Cache,
    pub inflight: InFlight,
}

impl AppState {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
            .gzip(true)
            .pool_max_idle_per_host(64)
            .pool_idle_timeout(Duration::from_secs(90))
            .tcp_keepalive(Duration::from_secs(60))
            .timeout(Duration::from_secs(15))
            .build()
            .expect("http client");
        Self {
            public: ScratchClient::new(http.clone()),
            http,
            sessions: DashMap::new(),
            login_limiter: RateLimiter::new(5, 60),
            api_limiter: RateLimiter::new(240, 60),
            public_limiter: RateLimiter::new(600, 60), // generous: cache+coalescing absorbs the load
            egress: EgressLimiter::new(),
            cache: Cache::new(20_000),
            inflight: InFlight::new(),
        }
    }
}
