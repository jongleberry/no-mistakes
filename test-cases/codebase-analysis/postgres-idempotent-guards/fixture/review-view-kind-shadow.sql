CREATE SCHEMA front;
CREATE SCHEMA archive;
CREATE VIEW front.summary AS SELECT 1 AS id;
CREATE MATERIALIZED VIEW archive.summary AS SELECT 2 AS id;
CREATE INDEX summary_idx ON archive.summary (id);
CREATE TABLE public.events (id integer);
CREATE TABLE public.unrelated (id integer);

DO $$ BEGIN
  IF current_setting('application_name') = 'move_view' THEN
    EXECUTE 'DROP VIEW front.summary';
    EXECUTE 'ALTER MATERIALIZED VIEW archive.summary SET SCHEMA front';
    EXECUTE 'ALTER MATERIALIZED VIEW IF EXISTS front.summary SET SCHEMA public';
  END IF;
END $$;
CREATE UNIQUE INDEX IF NOT EXISTS unrelated_idx ON public.unrelated (id);
CREATE UNIQUE INDEX IF NOT EXISTS summary_idx ON public.events (id);
