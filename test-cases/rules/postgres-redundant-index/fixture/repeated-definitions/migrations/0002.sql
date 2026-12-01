CREATE INDEX IF NOT EXISTS same_creator_idx ON events (creator_id);
DROP INDEX rebuilt_idx;
CREATE INDEX rebuilt_idx ON events (id DESC);

CREATE OR REPLACE FUNCTION lookup_event(integer) RETURNS integer LANGUAGE sql AS $$ SELECT $1 + 1 $$;
CREATE FUNCTION lookup_event(bigint) RETURNS bigint LANGUAGE sql AS $$ SELECT $1 $$;
DROP FUNCTION fresh_event(integer);
CREATE FUNCTION fresh_event(int) RETURNS integer LANGUAGE sql AS $$ SELECT $1 + 1 $$;

CREATE FUNCTION array_repeat(int[3][]) RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
CREATE FUNCTION array_repeat(_int4) RETURNS integer LANGUAGE sql AS $$ SELECT 3 $$;
CREATE FUNCTION array_repeat(bigint[]) RETURNS integer LANGUAGE sql AS $$ SELECT 4 $$;
DROP FUNCTION array_rebuild(int[]);
CREATE FUNCTION array_rebuild(pg_catalog._int4) RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
CREATE FUNCTION time_repeat(timestamp with time zone, character) RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
CREATE FUNCTION catalog_types(pg_catalog.int4, pg_catalog.text, float, float(24)) RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
DROP MATERIALIZED VIEW event_summary;
CREATE MATERIALIZED VIEW event_summary AS SELECT id FROM events;
CREATE INDEX event_summary_id ON event_summary (id);
ALTER SCHEMA reporting RENAME TO archived_reporting;
CREATE SCHEMA reporting;
CREATE FUNCTION reporting.event_count() RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
