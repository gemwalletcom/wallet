CREATE TABLE IF NOT EXISTS balances_changes (
    address_id INTEGER NOT NULL REFERENCES wallets_addresses (id) ON DELETE CASCADE,
    asset_id VARCHAR(128) NOT NULL REFERENCES assets (id) ON DELETE CASCADE,
    value VARCHAR(256) NOT NULL,
    created_at TIMESTAMP NOT NULL,
    PRIMARY KEY (address_id, asset_id, created_at)
);
