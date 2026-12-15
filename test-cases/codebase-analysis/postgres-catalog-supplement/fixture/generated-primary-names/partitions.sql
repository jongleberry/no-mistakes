CREATE SCHEMA loom;
CREATE TABLE loom.dyes (id integer PRIMARY KEY);
CREATE MATERIALIZED VIEW public.loom_sample AS SELECT 1 AS id;
CREATE INDEX warps_pkey ON public.loom_sample (id);
CREATE INDEX wefts_pkey ON public.loom_sample (id);
DO $$
BEGIN
    IF current_setting('fixture.move_sample', true) = 'on' THEN
        EXECUTE 'ALTER MATERIALIZED VIEW public.loom_sample SET SCHEMA loom';
    END IF;
END;
$$;

CREATE TABLE loom.warps (id bigint PRIMARY KEY, dye_id integer) PARTITION BY RANGE (id);
CREATE INDEX warps_dye_idx ON loom.warps (dye_id);
CREATE TABLE loom.warps_blue (
    id bigint NOT NULL,
    dye_id integer CONSTRAINT warps_blue_dye_fk REFERENCES loom.dyes (id)
);
CREATE INDEX warps_blue_dye_idx ON loom.warps_blue (dye_id);
ALTER TABLE loom.warps ATTACH PARTITION loom.warps_blue FOR VALUES FROM (0) TO (10);
DROP INDEX loom.warps_dye_idx;

CREATE TABLE loom.wefts (id bigint, dye_id integer) PARTITION BY RANGE (id);
CREATE TABLE loom.wefts_red PARTITION OF loom.wefts (
    CONSTRAINT wefts_red_dye_fk FOREIGN KEY (dye_id) REFERENCES loom.dyes (id)
) FOR VALUES FROM (0) TO (10);
CREATE INDEX wefts_red_dye_idx ON loom.wefts_red (dye_id);
ALTER TABLE loom.wefts ADD PRIMARY KEY (id);

CREATE TABLE loom.patterns (id bigint PRIMARY KEY);
CREATE TABLE loom.wefts_green PARTITION OF loom.wefts (
    CONSTRAINT wefts_green_pattern_fk FOREIGN KEY (id) REFERENCES loom.patterns (id)
) FOR VALUES FROM (10) TO (20) PARTITION BY RANGE (id);
CREATE TABLE loom.wefts_mint PARTITION OF loom.wefts_green (
    CONSTRAINT wefts_mint_dye_fk FOREIGN KEY (dye_id) REFERENCES loom.dyes (id)
) DEFAULT;
