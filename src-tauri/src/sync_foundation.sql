CREATE TABLE IF NOT EXISTS sync_identity (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    device_id TEXT NOT NULL UNIQUE,
    schema_version INTEGER NOT NULL CHECK (schema_version >= 1)
);
INSERT OR IGNORE INTO sync_identity(singleton, device_id, schema_version)
VALUES (1, lower(hex(randomblob(16))), 1);
