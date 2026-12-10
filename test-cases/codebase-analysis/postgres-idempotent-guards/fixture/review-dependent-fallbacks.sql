CREATE SCHEMA front;
CREATE SCHEMA app;
CREATE SCHEMA archive;
SET search_path TO front, app, archive, public;

CREATE TABLE app.dropped_parent (id integer, extra integer) PARTITION BY LIST (id);
CREATE TABLE app.dropped_child (id integer, extra integer);
CREATE TABLE archive.dropped_child (id integer, extra integer);
CREATE TABLE app.view_source (id integer);
CREATE VIEW app.view_name AS SELECT id FROM app.view_source;
CREATE VIEW archive.view_name AS SELECT 1 AS id;
CREATE VIEW public.keep_view AS SELECT 1 AS id;
CREATE TABLE app.changed_parent (id integer PRIMARY KEY) PARTITION BY LIST (id);
CREATE TABLE app.changed_child PARTITION OF app.changed_parent FOR VALUES IN (1);
CREATE TABLE public.leaf_consumer (id integer REFERENCES app.changed_child (id));
CREATE TABLE public.keep_table (id integer);

DO $$ BEGIN
  IF current_setting('application_name') = 'shadow' THEN
    CREATE TABLE front.dropped_parent (id integer);
    CREATE TABLE front.view_source (id integer);
    CREATE TABLE front.changed_parent (id integer);
  END IF;
  IF current_setting('application_name') = 'attach' THEN
    EXECUTE 'ALTER TABLE app.dropped_parent ATTACH PARTITION app.dropped_child DEFAULT';
  END IF;
  IF current_setting('application_name') = 'cascade' THEN
    ALTER TABLE changed_parent DROP COLUMN id CASCADE;
  END IF;
END $$;
DROP TABLE IF EXISTS dropped_parent;
ALTER TABLE dropped_child DROP COLUMN extra;
DROP TABLE IF EXISTS view_source CASCADE;
DROP VIEW IF EXISTS view_name;

CREATE TABLE app.resolved_parent (id integer PRIMARY KEY) PARTITION BY LIST (id);
CREATE TABLE app.possible_partition (id integer PRIMARY KEY);
CREATE VIEW public.partition_projection AS SELECT id FROM app.possible_partition;
CREATE TABLE public.partition_reference (id integer REFERENCES app.possible_partition (id));
DO $$ BEGIN
  IF current_setting('application_name') = 'attach' THEN
    EXECUTE 'ALTER TABLE app.resolved_parent ATTACH PARTITION app.possible_partition DEFAULT';
  END IF;
END $$;
DROP TABLE app.resolved_parent CASCADE;
CREATE TABLE IF NOT EXISTS app.view_name (id integer PRIMARY KEY);

CREATE VIEW front.rename_source AS SELECT 1 AS id;
CREATE VIEW app.renamed_view AS SELECT 2 AS id;
CREATE VIEW archive.renamed_view AS SELECT 3 AS id;
DO $$ BEGIN
  IF current_setting('application_name') = 'rename_view' THEN
    EXECUTE 'ALTER VIEW front.rename_source RENAME TO renamed_view';
  END IF;
  IF current_setting('application_name') = 'drop_view' THEN
    DROP VIEW app.renamed_view;
  END IF;
END $$;
DROP VIEW IF EXISTS renamed_view;
CREATE TABLE IF NOT EXISTS app.renamed_view (id integer PRIMARY KEY);

CREATE VIEW app.cascade_view AS SELECT 1 AS id;
CREATE VIEW archive.cascade_view AS SELECT 2 AS id;
CREATE VIEW public.fallback_projection AS SELECT id FROM archive.cascade_view;
DO $$ BEGIN
  IF current_setting('application_name') = 'drop_view' THEN
    DROP VIEW app.cascade_view;
  END IF;
END $$;
DROP VIEW IF EXISTS cascade_view CASCADE;

CREATE VIEW app.moved_view AS SELECT 1 AS id;
CREATE VIEW archive.moved_view AS SELECT 2 AS id;
DO $$ BEGIN
  IF current_setting('application_name') = 'move_view' THEN
    EXECUTE 'ALTER VIEW archive.moved_view SET SCHEMA front';
  END IF;
  IF current_setting('application_name') = 'drop_view' THEN
    DROP VIEW app.moved_view;
  END IF;
END $$;
DROP VIEW IF EXISTS moved_view;
CREATE TABLE IF NOT EXISTS app.moved_view (id integer PRIMARY KEY);

CREATE MATERIALIZED VIEW archive.event_summary AS SELECT 1 AS id;
CREATE INDEX event_id_idx ON archive.event_summary (id);
CREATE TABLE public.events_index_target (id integer);
DO $$ BEGIN
  IF current_setting('application_name') = 'move_view' THEN
    EXECUTE 'ALTER MATERIALIZED VIEW archive.event_summary SET SCHEMA public';
  END IF;
END $$;
CREATE UNIQUE INDEX IF NOT EXISTS event_id_idx ON public.events_index_target (id);

CREATE VIEW archive.chained_events AS SELECT 1 AS id UNION ALL SELECT 1 AS id;
DO $$ BEGIN
  IF current_setting('application_name') = 'move_view' THEN
    EXECUTE 'ALTER VIEW archive.chained_events SET SCHEMA front';
  END IF;
END $$;
ALTER VIEW IF EXISTS front.chained_events SET SCHEMA public;
CREATE TABLE IF NOT EXISTS public.chained_events (id integer PRIMARY KEY);

CREATE TABLE public.blocked_summary (id integer);
CREATE VIEW archive.blocked_summary AS SELECT 1 AS id;
DO $$ BEGIN
  IF to_regclass('public.blocked_summary') IS NULL THEN
    EXECUTE 'ALTER VIEW archive.blocked_summary SET SCHEMA public';
  END IF;
END $$;

CREATE SCHEMA backup;
CREATE SCHEMA extra;
CREATE MATERIALIZED VIEW archive.multi_summary AS SELECT 1 AS id;
CREATE MATERIALIZED VIEW extra.multi_summary AS SELECT 1 AS id;
CREATE INDEX fallback_idx ON extra.multi_summary (id);
CREATE TABLE public.fallback_index_target (id integer);
DO $$ BEGIN
  IF current_setting('application_name') = 'move_front' THEN
    EXECUTE 'ALTER MATERIALIZED VIEW archive.multi_summary SET SCHEMA front';
  ELSE
    EXECUTE 'ALTER MATERIALIZED VIEW extra.multi_summary SET SCHEMA backup';
  END IF;
END $$;
SET search_path TO front, backup, public;
ALTER MATERIALIZED VIEW multi_summary SET SCHEMA public;
CREATE UNIQUE INDEX IF NOT EXISTS fallback_idx ON public.fallback_index_target (id);

CREATE MATERIALIZED VIEW archive.known_fallback AS SELECT 1 AS id;
CREATE MATERIALIZED VIEW backup.known_fallback AS SELECT 2 AS id;
CREATE INDEX known_fallback_idx ON backup.known_fallback (id);
CREATE TABLE public.known_fallback_target (id integer);
DO $$ BEGIN
  IF current_setting('application_name') = 'move_front' THEN
    EXECUTE 'ALTER MATERIALIZED VIEW archive.known_fallback SET SCHEMA front';
  END IF;
END $$;
ALTER MATERIALIZED VIEW known_fallback SET SCHEMA public;
CREATE UNIQUE INDEX IF NOT EXISTS known_fallback_idx ON public.known_fallback_target (id);
