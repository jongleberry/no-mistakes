CREATE SCHEMA loom;
CREATE SCHEMA storage;
CREATE TABLE loom.dyes (id integer PRIMARY KEY);
CREATE TABLE storage.cloth (
    id integer,
    dye_id integer CONSTRAINT cloth_dye_fk REFERENCES loom.dyes (id)
) PARTITION BY RANGE (id);
CREATE TABLE loom.strips PARTITION OF storage.cloth FOR VALUES FROM (0) TO (5);
