CREATE TABLE items (
    id text PRIMARY KEY,
    g text GENERATED ALWAYS AS (lower(id)) STORED
);
SET search_path = public;
CREATE TABLE IF NOT EXISTS items (
    id text PRIMARY KEY,
    replacement text GENERATED ALWAYS AS (lower(id)) STORED
);