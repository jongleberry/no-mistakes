CREATE TABLE dyes (id integer PRIMARY KEY);
CREATE TABLE cloth (
    id integer,
    dye_id integer CONSTRAINT cloth_dye_fk REFERENCES dyes (id),
    trim_id integer
) PARTITION BY RANGE (id);
CREATE TABLE strips PARTITION OF cloth (
    CONSTRAINT strips_trim_fk FOREIGN KEY (trim_id) REFERENCES dyes (id)
) FOR VALUES FROM (0) TO (5);
CREATE TABLE rolls PARTITION OF cloth FOR VALUES FROM (5) TO (10);

CREATE TABLE silk (
    id integer,
    dye_id integer CONSTRAINT silk_dye_fk REFERENCES dyes (id),
    trim_id integer
) PARTITION BY RANGE (id);
CREATE TABLE ribbons PARTITION OF silk FOR VALUES FROM (0) TO (5);
CREATE TABLE cords PARTITION OF silk (
    CONSTRAINT cords_trim_fk FOREIGN KEY (trim_id) REFERENCES dyes (id)
) FOR VALUES FROM (5) TO (10);
CREATE TABLE bolts PARTITION OF cloth FOR VALUES FROM (10) TO (20) PARTITION BY RANGE (id);
CREATE TABLE scraps PARTITION OF bolts (
    CONSTRAINT scraps_trim_fk FOREIGN KEY (trim_id) REFERENCES dyes (id)
) FOR VALUES FROM (10) TO (15);
CREATE TABLE threads PARTITION OF silk FOR VALUES FROM (10) TO (15);
CREATE TABLE spools PARTITION OF silk FOR VALUES FROM (15) TO (20);
CREATE SCHEMA stock;
CREATE MATERIALIZED VIEW stock.sample AS SELECT 1 AS id;
CREATE INDEX fabric_pkey ON stock.sample (id);
DO $$
BEGIN
    IF current_setting('fixture.move_sample', true) = 'on' THEN
        EXECUTE 'ALTER MATERIALIZED VIEW stock.sample SET SCHEMA public';
    END IF;
END;
$$;
CREATE TABLE fabric (id bigint, dye_id integer) PARTITION BY RANGE (id);
CREATE TABLE fabric_blue PARTITION OF fabric (
    CONSTRAINT blue_pk PRIMARY KEY (id),
    CONSTRAINT blue_dye_fk FOREIGN KEY (dye_id) REFERENCES dyes (id)
) FOR VALUES FROM (0) TO (5);
ALTER TABLE fabric ADD PRIMARY KEY (id);

CREATE SCHEMA storage;
CREATE TABLE yarn (id integer) PARTITION BY RANGE (id);
CREATE TABLE storage.shelf PARTITION OF yarn FOR VALUES FROM (0) TO (10) PARTITION BY RANGE (id);
CREATE TABLE bundles PARTITION OF storage.shelf FOR VALUES FROM (0) TO (5);
CREATE TABLE skeins PARTITION OF storage.shelf FOR VALUES FROM (5) TO (10);
