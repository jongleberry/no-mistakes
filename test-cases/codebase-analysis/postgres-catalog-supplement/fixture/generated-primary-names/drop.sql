CREATE SCHEMA firing;
CREATE TABLE firing.kilns_pkey (id integer);
CREATE MATERIALIZED VIEW public.firing_sample AS SELECT 1 AS id;
CREATE INDEX kilns_pkey1 ON public.firing_sample (id);
DO $$
BEGIN
    IF current_setting('fixture.move_sample', true) = 'on' THEN
        EXECUTE 'ALTER MATERIALIZED VIEW public.firing_sample SET SCHEMA firing';
    END IF;
END;
$$;

CREATE TABLE firing.kilns (id bigint PRIMARY KEY, temperature integer NOT NULL);
ALTER TABLE firing.kilns DROP CONSTRAINT IF EXISTS kilns_pkey3;
