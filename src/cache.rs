use dashmap::DashMap;
use serde_json::Value;
use std::time::{Duration, Instant};

pub struct Cache {
    store: DashMap<String, (Value, Instant, Duration)>,
    max_entries: usize,
}

impl Cache {
    pub fn new(max_entries: usize) -> Self {
        Self {
            store: DashMap::new(),
            max_entries,
        }
    }

    pub fn get(&self, key: &str) -> Option<Value> {
        let entry = self.store.get(key)?;
        let (v, at, ttl) = entry.value();
        if at.elapsed() > *ttl {
            drop(entry);
            self.store.remove(key);
            return None;
        }
        Some(v.clone())
    }

    pub fn insert(&self, key: String, value: Value, ttl: Duration) {
        if self.store.len() >= self.max_entries {
            // eviction: drop expired, then arbitrary 10%
            self.store.retain(|_, (_, at, ttl)| at.elapsed() < *ttl);
            if self.store.len() >= self.max_entries {
                let victims: Vec<String> = self
                    .store
                    .iter()
                    .take(self.max_entries / 10)
                    .map(|e| e.key().clone())
                    .collect();
                for k in victims {
                    self.store.remove(&k);
                }
            }
        }
        self.store.insert(key, (value, Instant::now(), ttl));
    }
}

pub struct InFlight {
    inner: DashMap<String, tokio::sync::broadcast::Sender<Option<Value>>>,
}

impl InFlight {
    pub fn new() -> Self {
        Self {
            inner: DashMap::new(),
        }
    }

    pub fn begin(&self, key: &str) -> (bool, Option<tokio::sync::broadcast::Receiver<Option<Value>>>) {
        if let Some(tx) = self.inner.get(key) {
            return (false, Some(tx.subscribe()));
        }
        let (tx, _) = tokio::sync::broadcast::channel(1);
        match self.inner.entry(key.to_string()) {
            dashmap::mapref::entry::Entry::Occupied(e) => (false, Some(e.get().subscribe())),
            dashmap::mapref::entry::Entry::Vacant(e) => {
                e.insert(tx);
                (true, None)
            }
        }
    }

    pub fn complete(&self, key: &str, value: Option<Value>) {
        if let Some((_, tx)) = self.inner.remove(key) {
            let _ = tx.send(value);
        }
    }
}
