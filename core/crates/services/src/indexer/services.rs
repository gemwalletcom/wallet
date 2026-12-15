use std::sync::Arc;

use cacher::CacherClient;
use streamer::StreamProducer;

use super::IndexerClient;
use crate::Services;

impl Services {
    pub fn indexer(&self, cacher: CacherClient, stream_producer: StreamProducer) -> IndexerClient {
        IndexerClient::new(self.assets_repository(), cacher, Arc::new(stream_producer))
    }
}
