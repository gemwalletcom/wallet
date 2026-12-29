use std::collections::BTreeSet;

use diesel::dsl::exists;
use diesel::prelude::*;

use crate::models::api_client::{NewApiClientRow, NewApiClientScopeRow};
use crate::models::{ApiClientGrant, ApiClientResource, ApiClientRow, ApiClientScope};
use crate::schema::{api_client_scopes, api_clients};
use crate::{DatabaseClient, DatabaseError};

pub trait ApiClientsRepository {
    fn add_api_client_grants(&mut self, values: Vec<ApiClientGrant>) -> Result<usize, DatabaseError>;
    fn set_api_client_secret(&mut self, name: &str, secret: &str) -> Result<usize, DatabaseError>;
    fn get_api_client_enabled(&mut self, secret: &str, scope: ApiClientScope, resource: ApiClientResource) -> Result<bool, DatabaseError>;
}

impl ApiClientsRepository for DatabaseClient {
    fn add_api_client_grants(&mut self, values: Vec<ApiClientGrant>) -> Result<usize, DatabaseError> {
        if values.is_empty() {
            return Ok(0);
        }

        let names = values.iter().map(|value| value.client_name.clone()).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>();
        let rows = names.iter().map(|name| NewApiClientRow { name: name.clone() }).collect::<Vec<_>>();
        diesel::insert_into(api_clients::table).values(rows).on_conflict(api_clients::name).do_nothing().execute(&mut self.connection)?;
        let clients = api_clients::table.filter(api_clients::name.eq_any(names)).select(ApiClientRow::as_select()).load(&mut self.connection)?;

        let scopes = values
            .into_iter()
            .filter_map(|value| {
                clients.iter().find(|client| client.name == value.client_name).map(|client| NewApiClientScopeRow {
                    client_id: client.id,
                    scope: value.scope,
                    resource: value.resource.as_str().to_string(),
                })
            })
            .collect::<Vec<_>>();

        Ok(diesel::insert_into(api_client_scopes::table)
            .values(scopes)
            .on_conflict((api_client_scopes::client_id, api_client_scopes::scope, api_client_scopes::resource))
            .do_nothing()
            .execute(&mut self.connection)?)
    }

    fn set_api_client_secret(&mut self, name: &str, secret: &str) -> Result<usize, DatabaseError> {
        Ok(diesel::update(api_clients::table.filter(api_clients::name.eq(name))).set(api_clients::secret.eq(secret)).execute(&mut self.connection)?)
    }

    fn get_api_client_enabled(&mut self, secret_value: &str, scope_value: ApiClientScope, resource_value: ApiClientResource) -> Result<bool, DatabaseError> {
        let grants = api_clients::table
            .inner_join(api_client_scopes::table)
            .filter(api_clients::secret.eq(secret_value))
            .filter(api_clients::enabled.eq(true))
            .filter(api_client_scopes::scope.eq(scope_value))
            .filter(api_client_scopes::resource.eq(resource_value.as_str()));
        Ok(diesel::select(exists(grants)).get_result(&mut self.connection)?)
    }
}

#[cfg(all(test, feature = "database_integration_tests"))]
mod database_integration_tests {
    use crate::{ApiClientGrant, ApiClientResource, ApiClientScope, ApiClientsRepository, Database, DatabaseError};

    #[tokio::test]
    async fn test_add_api_client_grants() {
        let grant = |client_name: &str, scope| ApiClientGrant {
            client_name: client_name.to_string(),
            scope,
            resource: ApiClientResource::Global,
        };
        let grants = vec![grant("test-first", ApiClientScope::ChainRead), grant("test-first", ApiClientScope::AdminWrite), grant("test-second", ApiClientScope::ChainRead)];
        let extended = [grants.clone(), vec![grant("test-second", ApiClientScope::AdminWrite), grant("test-third", ApiClientScope::ChainRead)]].concat();

        let (added, enabled) = Database::mock()
            .run(move |client| -> Result<_, DatabaseError> {
                let added = [client.add_api_client_grants(grants)?, client.add_api_client_grants(extended)?, client.add_api_client_grants(vec![])?];
                client.set_api_client_secret("test-third", "secret")?;
                let enabled = [
                    client.get_api_client_enabled("secret", ApiClientScope::ChainRead, ApiClientResource::Global)?,
                    client.get_api_client_enabled("secret", ApiClientScope::AdminWrite, ApiClientResource::Global)?,
                    client.get_api_client_enabled("unknown", ApiClientScope::ChainRead, ApiClientResource::Global)?,
                ];
                Ok((added, enabled))
            })
            .await
            .unwrap();

        assert_eq!(added, [3, 2, 0]);
        assert_eq!(enabled, [true, false, false]);
    }
}
