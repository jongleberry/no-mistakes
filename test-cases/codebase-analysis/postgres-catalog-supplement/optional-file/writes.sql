CREATE TABLE measures (
    id bigint,
    doubled bigint GENERATED ALWAYS AS (id * 2) STORED
);
CREATE TABLE labels (name text);
CREATE INDEX ON labels ((1));
