use crate::retry::with_retries;
use jsonwebtoken::{DecodingKey, jwk::JwkSet};
use std::{sync::RwLock, time::Duration};
use tokio::sync::Mutex;
use tokio::time::Instant;

const MIN_REFRESH_INTERVAL: Duration = Duration::from_secs(30);

pub struct JwksCache {
    url: String,
    client: reqwest::Client,
    keys: RwLock<JwkSet>,    // read on every request, briefly
    refresh: Mutex<Instant>, // only one refresh at a time; holds last_fetch
}

impl JwksCache {
    fn lookup(&self, kid: &str) -> Option<DecodingKey> {
        let keys = self.keys.read().unwrap();
        keys.find(kid)
            .and_then(|jwk| DecodingKey::from_jwk(jwk).ok())
    }

    async fn fetch(client: &reqwest::Client, url: &str) -> Result<JwkSet, reqwest::Error> {
        client
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
    }

    pub async fn load(url: &str) -> Result<Self, reqwest::Error> {
        let client: reqwest::Client = reqwest::Client::new();
        let jwks_with_retries = with_retries("auth server jwks", 5, async || {
            Self::fetch(&client, url).await
        })
        .await
        .expect("could not reach auth-server's jwks url");

        Ok(Self::with_keys(url, jwks_with_retries))
    }

    /// Build the cache from keys you already have (tests; also used by `load`).
    pub fn with_keys(url: &str, keys: JwkSet) -> Self {
        Self {
            url: url.to_owned(),
            client: reqwest::Client::new(),
            keys: RwLock::new(keys),
            refresh: Mutex::new(Instant::now()),
        }
    }

    pub async fn get(&self, kid: &str) -> Option<DecodingKey> {
        // 1. Fast path: the key is already cached (almost every request ends here)
        if let Some(key) = self.lookup(kid) {
            return Some(key);
        }

        // 2. Unknown kid: wait for our turn to refresh (only one refresh at a time)
        let mut last_fetch = self.refresh.lock().await;

        // 3. Check again: while we waited, another request may have refreshed already
        if let Some(key) = self.lookup(kid) {
            return Some(key);
        }

        // 4. Rate limit: refetched recently → this kid really doesn't exist
        if last_fetch.elapsed() < MIN_REFRESH_INTERVAL {
            tracing::debug!(
                kid,
                "unknown kid; JWKS was refreshed recently, not refetching"
            );
            return None;
        }
        *last_fetch = Instant::now(); // set BEFORE fetching, so failed fetches are rate-limited too

        // 5. Refetch; on success, swap in the new key set
        match Self::fetch(&self.client, &self.url).await {
            Ok(new_keys) => *self.keys.write().unwrap() = new_keys,
            Err(e) => tracing::warn!(error = %e, "JWKS refresh failed"),
        }
        self.lookup(kid)
    } // the refresh lock (`last_fetch`) is released here
}
