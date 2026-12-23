-- DEV-003.2: normalized household and initial expected financial configuration.
-- Monthly review/actual history tables will arrive in a later migration.
CREATE TABLE households (
    id TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    singleton INTEGER NOT NULL DEFAULT 1 UNIQUE CHECK (singleton = 1),
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    currency TEXT NOT NULL DEFAULT 'USD' CHECK (currency = 'USD'),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'inactive', 'archived')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE TABLE members (
    id TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    household_id TEXT NOT NULL REFERENCES households(id) ON DELETE RESTRICT,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'inactive', 'archived')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (household_id, id)
) STRICT;

CREATE TABLE categories (
    id TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    household_id TEXT NOT NULL REFERENCES households(id) ON DELETE RESTRICT,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    kind TEXT NOT NULL CHECK (kind IN ('income', 'expense')),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'inactive', 'archived')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (household_id, id, kind)
) STRICT;

CREATE TABLE financial_items (
    id TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    household_id TEXT NOT NULL REFERENCES households(id) ON DELETE RESTRICT,
    kind TEXT NOT NULL CHECK (kind IN ('income', 'expense')),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'inactive', 'archived')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (household_id, id, kind)
) STRICT;

CREATE TABLE financial_item_versions (
    id TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 36),
    household_id TEXT NOT NULL,
    item_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('income', 'expense')),
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    category_id TEXT NOT NULL,
    owner_member_id TEXT,
    expected_cents INTEGER NOT NULL CHECK (expected_cents BETWEEN 1 AND 9007199254740991),
    recurrence TEXT NOT NULL CHECK (recurrence IN ('monthly', 'annual', 'one_time')),
    effective_month TEXT NOT NULL
        CHECK (effective_month GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]'
            AND substr(effective_month, 1, 4) <> '0000'
            AND substr(effective_month, 6, 2) BETWEEN '01' AND '12'),
    anchor_month TEXT NOT NULL
        CHECK (anchor_month GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]'
            AND substr(anchor_month, 1, 4) <> '0000'
            AND substr(anchor_month, 6, 2) BETWEEN '01' AND '12'),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'inactive', 'archived')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (item_id, effective_month),
    FOREIGN KEY (household_id, item_id, kind)
        REFERENCES financial_items(household_id, id, kind) ON DELETE RESTRICT,
    FOREIGN KEY (household_id, category_id, kind)
        REFERENCES categories(household_id, id, kind) ON DELETE RESTRICT,
    FOREIGN KEY (household_id, owner_member_id)
        REFERENCES members(household_id, id) ON DELETE RESTRICT
) STRICT;

CREATE INDEX financial_item_versions_owner ON financial_item_versions(household_id, owner_member_id);
CREATE INDEX financial_item_versions_category ON financial_item_versions(household_id, category_id);

CREATE TRIGGER financial_item_kind_immutable
BEFORE UPDATE OF kind ON financial_items
WHEN NEW.kind <> OLD.kind
BEGIN
    SELECT RAISE(ABORT, 'financial item kind cannot change');
END;
