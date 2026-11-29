CREATE TABLE events (id integer, creator_id bigint);
CREATE INDEX same_creator_idx ON events (creator_id);
CREATE INDEX rebuilt_idx ON events (id);

CREATE FUNCTION lookup_event(integer) RETURNS integer LANGUAGE sql AS $$ SELECT $1 $$;
CREATE FUNCTION fresh_event(int) RETURNS integer LANGUAGE sql AS $$ SELECT $1 $$;

CREATE MATERIALIZED VIEW event_summary AS SELECT id FROM events;
CREATE INDEX event_summary_id ON event_summary (id);
CREATE SCHEMA reporting;
CREATE FUNCTION reporting.event_count() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;

CREATE FUNCTION array_repeat(integer[]) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
CREATE FUNCTION array_rebuild(integer[]) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
CREATE FUNCTION time_repeat(timestamptz, char) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;

CREATE FUNCTION catalog_types(integer, text, double precision, real) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
