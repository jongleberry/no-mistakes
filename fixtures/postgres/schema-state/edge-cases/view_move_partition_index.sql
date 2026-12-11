CREATE SCHEMA app;
CREATE SCHEMA archive;
CREATE TABLE app.events (id integer) PARTITION BY RANGE (id);
CREATE TABLE archive.events_2026 PARTITION OF app.events
    FOR VALUES FROM (1) TO (100) PARTITION BY RANGE (id);
CREATE TABLE archive.events_leaf PARTITION OF archive.events_2026
    FOR VALUES FROM (1) TO (100);
CREATE MATERIALIZED VIEW public.summary AS SELECT 1 AS id;
CREATE INDEX events_2026_id_idx ON public.summary (id);
DO $$
BEGIN
    IF current_setting('app.move_summary', true) = 'on' THEN
        EXECUTE 'ALTER MATERIALIZED VIEW public.summary SET SCHEMA archive';
    END IF;
END;
$$;
CREATE INDEX events_id_idx ON app.events (id);
