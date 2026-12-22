use std::error::Error;
use std::sync::Arc;

use primitives::Chain;
use storage::ParserState;

use super::repository::Repository;

pub struct ParserStateService {
    chain: Chain,
    repository: Arc<dyn Repository>,
}

impl ParserStateService {
    pub(crate) fn new(chain: Chain, repository: Arc<dyn Repository>) -> Self {
        Self { chain, repository }
    }

    pub async fn get_state(&self) -> Result<ParserState, Box<dyn Error + Send + Sync>> {
        Ok(self.repository.get_parser_state(self.chain).await?)
    }

    pub async fn set_blocks(&self, previous_block: i64, current_block: i64, latest_block: i64) -> Result<bool, Box<dyn Error + Send + Sync>> {
        Ok(self.repository.set_parser_blocks(self.chain, previous_block, current_block, latest_block).await? > 0)
    }
}
