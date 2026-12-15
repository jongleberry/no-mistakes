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

CREATE TABLE archive.jobs (
    id bigint PRIMARY KEY,
    payload text CONSTRAINT jobs_pkey99 NOT NULL
);
ALTER TABLE archive.jobs DROP CONSTRAINT jobs_pkey99;

CREATE TABLE archive.tasks (id bigint PRIMARY KEY) PARTITION BY RANGE (id);
ALTER TABLE archive.tasks RENAME CONSTRAINT tasks_pkey TO renamed;
CREATE TABLE archive.tasks_child PARTITION OF archive.tasks DEFAULT;
