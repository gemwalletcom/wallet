DELETE FROM api_client_scopes WHERE scope = 'webhooks_fiat' AND resource = 'topper';
DELETE FROM fiat_providers WHERE id = 'topper';
