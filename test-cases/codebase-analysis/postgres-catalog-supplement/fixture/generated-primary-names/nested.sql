CREATE SCHEMA loom;
CREATE TABLE loom.dyes (id integer PRIMARY KEY);
CREATE MATERIALIZED VIEW public.loom_sample AS SELECT 1 AS id;
CREATE INDEX cloth_pkey ON public.loom_sample (id);
DO $$
BEGIN
    IF current_setting('fixture.move_sample', true) = 'on' THEN
        EXECUTE 'ALTER MATERIALIZED VIEW public.loom_sample SET SCHEMA loom';
    END IF;
END;
$$;
CREATE TABLE loom.cloth (
    id bigint PRIMARY KEY,
    base_id integer CONSTRAINT cloth_base_fk REFERENCES loom.dyes (id),
    dye_id integer
) PARTITION BY RANGE (id);
CREATE TABLE loom.rolls (id bigint NOT NULL, base_id integer, dye_id integer)
    PARTITION BY RANGE (id);
CREATE TABLE loom.strips PARTITION OF loom.rolls (
    CONSTRAINT strips_dye_fk FOREIGN KEY (dye_id) REFERENCES loom.dyes (id)
) FOR VALUES FROM (0) TO (5);
ALTER TABLE loom.cloth ATTACH PARTITION loom.rolls FOR VALUES FROM (0) TO (10);
