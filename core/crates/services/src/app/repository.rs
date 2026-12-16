use async_trait::async_trait;
use primitives::{FeaturePolicy, FiatProviderCountry, Release};
use storage::{Database, DatabaseError, FeaturesRepository, FiatRepository, ReleasesRepository};

#[async_trait]
pub(crate) trait Repository: Send + Sync {
    async fn get_releases(&self) -> Result<Vec<Release>, DatabaseError>;
    async fn get_features(&self) -> Result<Vec<FeaturePolicy>, DatabaseError>;
    async fn get_fiat_providers_countries(&self, country: &str) -> Result<Vec<FiatProviderCountry>, DatabaseError>;
}

pub(crate) struct PostgresRepository {
    database: Database,
}

impl PostgresRepository {
    pub(crate) fn new(database: Database) -> Self {
        Self { database }
    }
}

#[async_trait]
impl Repository for PostgresRepository {
    async fn get_releases(&self) -> Result<Vec<Release>, DatabaseError> {
        self.database.run(ReleasesRepository::get_releases).await
    }

    async fn get_features(&self) -> Result<Vec<FeaturePolicy>, DatabaseError> {
        self.database.run(FeaturesRepository::get_features).await
    }

    async fn get_fiat_providers_countries(&self, country: &str) -> Result<Vec<FiatProviderCountry>, DatabaseError> {
        let country = country.to_string();
        self.database.run(move |client| client.get_fiat_providers_countries(&country)).await
    }
}
