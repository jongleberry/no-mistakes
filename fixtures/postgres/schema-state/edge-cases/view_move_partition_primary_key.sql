CREATE SCHEMA archive;
CREATE MATERIALIZED VIEW public.summary AS SELECT 1 AS id;
CREATE INDEX jobs_pkey ON public.summary (id);
CREATE INDEX tasks_pkey ON public.summary (id);
DO $$
BEGIN
    IF current_setting('app.move_summary', true) = 'on' THEN
        EXECUTE 'ALTER MATERIALIZED VIEW public.summary SET SCHEMA archive';
    END IF;
END;
$$;

CREATE TABLE archive.jobs (id bigint) PARTITION BY RANGE (id);
CREATE TABLE archive.jobs_default PARTITION OF archive.jobs DEFAULT;
ALTER TABLE archive.jobs ADD PRIMARY KEY (id);

CREATE TABLE archive.tasks (id bigint PRIMARY KEY) PARTITION BY RANGE (id);
CREATE TABLE archive.tasks_default PARTITION OF archive.tasks DEFAULT;
CREATE TABLE archive.tasks_future (id bigint NOT NULL) PARTITION BY RANGE (id);
CREATE TABLE archive.tasks_future_leaf PARTITION OF archive.tasks_future
    FOR VALUES FROM (100) TO (200);
ALTER TABLE archive.tasks ATTACH PARTITION archive.tasks_future
    FOR VALUES FROM (100) TO (200);

CREATE TABLE archive.controls (id bigint PRIMARY KEY) PARTITION BY RANGE (id);
CREATE TABLE archive.controls_default PARTITION OF archive.controls DEFAULT;
