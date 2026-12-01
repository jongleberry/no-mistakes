CREATE TABLE events (id integer, creator_id bigint);
CREATE INDEX same_creator_idx ON events (creator_id);
CREATE INDEX rebuilt_idx ON events (id);

CREATE FUNCTION lookup_event(integer) RETURNS integer LANGUAGE sql AS $$ SELECT $1 $$;
CREATE FUNCTION fresh_event(integer) RETURNS integer LANGUAGE sql AS $$ SELECT $1 $$;
