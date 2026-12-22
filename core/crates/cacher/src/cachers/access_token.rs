use std::{error::Error, time::Duration};

use gem_tracing::warn_with_fields;
use primitives::{AccessTokenCacher, CacheFuture};
use tokio::sync::Semaphore;

use crate::{CacheKey, CacherClient};

pub struct AccessTokenCacherClient {
    cacher: CacherClient,
    provider: String,
    expiration_margin: Duration,
    refresh: Semaphore,
}

impl AccessTokenCacherClient {
    pub fn new(cacher: CacherClient, provider: &str, expiration_margin: Duration) -> Self {
        Self {
            cacher,
            provider: provider.to_string(),
            expiration_margin,
            refresh: Semaphore::new(1),
        }
    }

    async fn cached_access_token(&self) -> Option<String> {
        match self.get().await {
            Ok(access_token) => access_token,
            Err(error) => {
                warn_with_fields!("access token cache read failed", provider = self.provider.as_str(), error = error.as_ref());
                None
            }
        }
    }

    async fn get(&self) -> Result<Option<String>, Box<dyn Error + Send + Sync>> {
        self.cacher.get(CacheKey::AccessToken(&self.provider, Duration::ZERO)).await
    }

    async fn set(&self, access_token: &str, provider_ttl: Duration) -> Result<(), Box<dyn Error + Send + Sync>> {
        let ttl = provider_ttl.saturating_sub(self.expiration_margin);
        if ttl.is_zero() {
            return Ok(());
        }

        self.cacher.set(CacheKey::AccessToken(&self.provider, ttl), &access_token).await
    }
}

impl AccessTokenCacher for AccessTokenCacherClient {
    fn get_or_refresh<'a>(&'a self, refresh: CacheFuture<'a, (String, Duration)>) -> CacheFuture<'a, String> {
        Box::pin(async move {
            if let Some(access_token) = self.cached_access_token().await {
                return Ok(access_token);
            }

            let _permit = self.refresh.acquire().await?;
            if let Some(access_token) = self.cached_access_token().await {
                return Ok(access_token);
            }

            let (access_token, ttl) = refresh.await?;
            if let Err(error) = self.set(&access_token, ttl).await {
                warn_with_fields!("access token cache write failed", provider = self.provider.as_str(), error = error.as_ref());
            }
            Ok(access_token)
        })
    }
}
