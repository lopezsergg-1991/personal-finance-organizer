-- Singleton marker committed in the same transaction as a legacy household.
-- The SHA-256 identifies the exact original JSON, not a reserialized equivalent.
CREATE TABLE legacy_import (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    household_id TEXT NOT NULL REFERENCES households(id) ON DELETE RESTRICT,
    source_sha256 TEXT NOT NULL
        CHECK (length(source_sha256) = 64 AND source_sha256 NOT GLOB '*[^0-9a-f]*'),
    effective_month TEXT NOT NULL
        CHECK (effective_month GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]'
            AND substr(effective_month, 1, 4) <> '0000'
            AND substr(effective_month, 6, 2) BETWEEN '01' AND '12'),
    imported_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
