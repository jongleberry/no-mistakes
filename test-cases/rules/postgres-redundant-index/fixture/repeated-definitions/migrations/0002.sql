CREATE INDEX IF NOT EXISTS same_creator_idx ON events (creator_id);
DROP INDEX rebuilt_idx;
CREATE INDEX rebuilt_idx ON events (id DESC);

CREATE OR REPLACE FUNCTION lookup_event(integer) RETURNS integer LANGUAGE sql AS $$ SELECT $1 + 1 $$;
CREATE FUNCTION lookup_event(bigint) RETURNS bigint LANGUAGE sql AS $$ SELECT $1 $$;
DROP FUNCTION fresh_event(integer);
CREATE FUNCTION fresh_event(int) RETURNS integer LANGUAGE sql AS $$ SELECT $1 + 1 $$;

DROP MATERIALIZED VIEW event_summary;
CREATE MATERIALIZED VIEW event_summary AS SELECT id FROM events;
CREATE INDEX event_summary_id ON event_summary (id);
ALTER SCHEMA reporting RENAME TO archived_reporting;
CREATE SCHEMA reporting;
CREATE FUNCTION reporting.event_count() RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
