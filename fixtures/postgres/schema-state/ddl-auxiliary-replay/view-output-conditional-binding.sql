CREATE SCHEMA archive;
CREATE SCHEMA audit;
CREATE TABLE public.events (id uuid);
CREATE TABLE audit.events (id uuid);
DO $$ BEGIN
  IF current_setting('app.use_archive', true) = 'on' THEN
    CREATE VIEW archive.events AS SELECT 1 AS id;
  END IF;
END $$;
SET search_path = archive, public, audit;
CREATE MATERIALIZED VIEW public.unqualified_event_ids AS
    WITH source AS (SELECT id FROM events)
    SELECT id FROM source;
CREATE MATERIALIZED VIEW public.qualified_event_ids AS
    WITH source AS (SELECT id FROM public.events)
    SELECT id FROM source;
