use std::{collections::HashMap, error::Error, sync::Mutex};

use async_trait::async_trait;
use cacher::{CachedFiatQuote, FiatQuoteCacher};

#[derive(Default)]
pub(crate) struct MemoryFiatQuoteCacher {
    quotes: Mutex<HashMap<(i32, i32, String), CachedFiatQuote>>,
}

#[async_trait]
impl FiatQuoteCacher for MemoryFiatQuoteCacher {
    async fn set_quotes(&self, device_id: i32, wallet_id: i32, quotes: &[(String, CachedFiatQuote)]) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.quotes.lock().unwrap().extend(quotes.iter().map(|(quote_id, quote)| ((device_id, wallet_id, quote_id.clone()), quote.clone())));
        Ok(())
    }

    async fn quote(&self, device_id: i32, wallet_id: i32, quote_id: &str) -> Result<Option<CachedFiatQuote>, Box<dyn Error + Send + Sync>> {
        Ok(self.quotes.lock().unwrap().get(&(device_id, wallet_id, quote_id.to_string())).cloned())
    }
}
