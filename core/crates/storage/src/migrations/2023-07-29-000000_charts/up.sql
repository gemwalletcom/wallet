CREATE TABLE IF NOT EXISTS charts (
    price_id VARCHAR(256) NOT NULL REFERENCES prices (id) ON DELETE CASCADE,
    price float NOT NULL,
    created_at TIMESTAMP NOT NULL,
    PRIMARY KEY (price_id, created_at)
);

CREATE TABLE IF NOT EXISTS charts_hourly (
    price_id VARCHAR(256) NOT NULL REFERENCES prices (id) ON DELETE CASCADE,
    price float NOT NULL,
    created_at TIMESTAMP NOT NULL,
    PRIMARY KEY (price_id, created_at)
);

CREATE TABLE IF NOT EXISTS charts_daily (
    price_id VARCHAR(256) NOT NULL REFERENCES prices (id) ON DELETE CASCADE,
    price float NOT NULL,
    created_at TIMESTAMP NOT NULL,
    PRIMARY KEY (price_id, created_at)
);

-- indexes
CREATE INDEX IF NOT EXISTS idx_charts_created_at ON charts (created_at);
CREATE INDEX IF NOT EXISTS idx_charts_hourly_created_at ON charts_hourly (created_at);
CREATE INDEX IF NOT EXISTS idx_charts_daily_created_at ON charts_daily (created_at);

ALTER TABLE charts SET (autovacuum_vacuum_scale_factor = 0.02, autovacuum_vacuum_threshold = 1000);
ALTER TABLE charts_hourly SET (autovacuum_vacuum_scale_factor = 0.02, autovacuum_vacuum_threshold = 500);
ALTER TABLE charts_daily SET (autovacuum_vacuum_scale_factor = 0.02, autovacuum_vacuum_threshold = 500);
