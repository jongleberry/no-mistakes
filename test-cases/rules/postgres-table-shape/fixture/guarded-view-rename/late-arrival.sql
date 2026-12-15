CREATE SCHEMA archive;
CREATE SCHEMA audit;
CREATE SCHEMA staging;
CREATE SCHEMA reporting;
CREATE VIEW audit.events AS SELECT 1 AS id;
CREATE VIEW public.events AS SELECT 1 AS id;
CREATE TABLE public.items (id integer, note text);
DO $$ BEGIN
  IF current_setting('app.use_archive', true) = 'on' THEN
    CREATE VIEW archive.events AS SELECT 1 AS id;
  END IF;
END $$;
SET search_path = archive, staging, public;
CREATE VIEW public.summary AS SELECT id FROM events;
ALTER VIEW audit.events SET SCHEMA staging;
ALTER VIEW staging.events SET SCHEMA reporting;
