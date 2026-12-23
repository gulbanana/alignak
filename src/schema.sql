CREATE TABLE part (
    id       TEXT PRIMARY KEY,
    name     TEXT NOT NULL,
    category TEXT NOT NULL,
    icon     BLOB                                   -- PNG, at most 128 x 128
) STRICT;

CREATE TABLE machine (
    id             TEXT PRIMARY KEY,
    name           TEXT NOT NULL,
    plural         TEXT NOT NULL,                   -- empty: use the name
    icon           BLOB,
    megawatts      INTEGER NOT NULL,                -- negative: a generator
    special_output TEXT CHECK (special_output IN ('power', 'transport', 'coupons'))
) STRICT;

CREATE TABLE recipe (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    machine_id TEXT REFERENCES machine
) STRICT;

CREATE TABLE item (
    id        TEXT PRIMARY KEY,
    recipe_id TEXT NOT NULL REFERENCES recipe ON DELETE CASCADE,
    part_id   TEXT REFERENCES part,
    role      TEXT NOT NULL CHECK (role IN ('ingredient', 'product', 'byproduct')),
    rate      REAL NOT NULL                         -- per minute
) STRICT;

CREATE TABLE facility (
    id       TEXT PRIMARY KEY,
    name     TEXT NOT NULL,
    category TEXT NOT NULL,
    notes    TEXT NOT NULL
) STRICT;

CREATE TABLE process (
    id          TEXT PRIMARY KEY,
    facility_id TEXT NOT NULL REFERENCES facility ON DELETE CASCADE,
    recipe_id   TEXT REFERENCES recipe,
    machines    REAL NOT NULL,
    shards      INTEGER NOT NULL,
    amplified   INTEGER NOT NULL CHECK (amplified IN (0, 1))
) STRICT;

CREATE TABLE transfer (
    id      TEXT PRIMARY KEY,
    from_id TEXT REFERENCES facility,
    to_id   TEXT REFERENCES facility,
    part_id TEXT REFERENCES part,
    rate    REAL NOT NULL,                          -- per minute
    CHECK (from_id IS NOT NULL OR to_id IS NOT NULL)
) STRICT;

CREATE TABLE setting (                              -- 'augmenters'
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;
