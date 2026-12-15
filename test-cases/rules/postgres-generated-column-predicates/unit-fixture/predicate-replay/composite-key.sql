CREATE TABLE composite (
    a text,
    b text,
    extra text,
    g text GENERATED ALWAYS AS (lower(b)) STORED,
    PRIMARY KEY (a, b)
);
ALTER TABLE composite DROP COLUMN extra;
CREATE TABLE broken_pk (
    a text,
    b text,
    g text GENERATED ALWAYS AS (lower(b)) STORED,
    PRIMARY KEY (a, b)
);
ALTER TABLE broken_pk DROP COLUMN a;
CREATE TABLE cascaded (
    a text PRIMARY KEY,
    g text GENERATED ALWAYS AS (lower(a)) STORED
);
ALTER TABLE cascaded DROP COLUMN a CASCADE;