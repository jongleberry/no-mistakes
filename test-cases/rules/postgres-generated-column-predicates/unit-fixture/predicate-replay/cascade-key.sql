CREATE TABLE broken (
    a text,
    b text,
    g text GENERATED ALWAYS AS (lower(a)) STORED,
    h text GENERATED ALWAYS AS (lower(b)) STORED,
    PRIMARY KEY (g, b)
);
ALTER TABLE broken DROP COLUMN a CASCADE;
CREATE TABLE chained (
    a text,
    b text,
    g text GENERATED ALWAYS AS (lower(a)) STORED,
    k text GENERATED ALWAYS AS (lower(g)) STORED,
    h text GENERATED ALWAYS AS (lower(b)) STORED,
    PRIMARY KEY (k, b)
);
ALTER TABLE chained DROP COLUMN a CASCADE;
CREATE TABLE preserved (
    a text,
    b text PRIMARY KEY,
    g text GENERATED ALWAYS AS (lower(a)) STORED,
    h text GENERATED ALWAYS AS (lower(b)) STORED
);
ALTER TABLE preserved DROP COLUMN a CASCADE;