CREATE SCHEMA loom;
CREATE SCHEMA storage;
CREATE TABLE loom.dyes (id integer PRIMARY KEY);
CREATE TABLE loom.cloth (
    id integer,
    dye_id integer CONSTRAINT cloth_dye_fk REFERENCES loom.dyes (id),
    trim_id integer,
    base_id integer
) PARTITION BY RANGE (id);
CREATE TABLE storage.rolls PARTITION OF loom.cloth (
    CONSTRAINT rolls_trim_fk FOREIGN KEY (trim_id) REFERENCES loom.dyes (id)
) FOR VALUES FROM (0) TO (10) PARTITION BY RANGE (id);
CREATE TABLE loom.strips PARTITION OF storage.rolls (
    CONSTRAINT strips_base_fk FOREIGN KEY (base_id) REFERENCES loom.dyes (id)
) FOR VALUES FROM (0) TO (5);
