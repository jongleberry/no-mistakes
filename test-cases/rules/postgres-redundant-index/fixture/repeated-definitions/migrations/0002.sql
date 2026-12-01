CREATE INDEX IF NOT EXISTS same_creator_idx ON events (creator_id);
DROP INDEX rebuilt_idx;
CREATE INDEX rebuilt_idx ON events (id DESC);

CREATE OR REPLACE FUNCTION lookup_event(integer) RETURNS integer LANGUAGE sql AS $$ SELECT $1 + 1 $$;
CREATE FUNCTION lookup_event(bigint) RETURNS bigint LANGUAGE sql AS $$ SELECT $1 $$;
DROP FUNCTION fresh_event(integer);
CREATE FUNCTION fresh_event(integer) RETURNS integer LANGUAGE sql AS $$ SELECT $1 + 1 $$;
