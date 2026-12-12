CREATE SCHEMA loom;
CREATE TABLE loom.dyes (id integer PRIMARY KEY);
CREATE TABLE loom.batches (
    id bigint,
    dye_id integer REFERENCES loom.dyes (id),
    details jsonb
) PARTITION BY RANGE (id);
CREATE TABLE loom.batches_small PARTITION OF loom.batches FOR VALUES FROM (0) TO (100);
