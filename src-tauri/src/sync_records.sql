CREATE TABLE IF NOT EXISTS sync_changes (
 revision INTEGER PRIMARY KEY AUTOINCREMENT,
 collection TEXT NOT NULL,
 record_id TEXT NOT NULL,
 payload TEXT,
 deleted INTEGER NOT NULL CHECK(deleted IN (0,1)),
 device_id TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS sync_records (
 collection TEXT NOT NULL,
 record_id TEXT NOT NULL,
 payload TEXT,
 deleted INTEGER NOT NULL CHECK(deleted IN (0,1)),
 revision INTEGER NOT NULL,
 device_id TEXT NOT NULL,
 PRIMARY KEY(collection,record_id)
);
UPDATE sync_identity SET schema_version=2 WHERE schema_version=1;
