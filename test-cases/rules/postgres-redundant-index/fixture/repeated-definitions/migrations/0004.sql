CREATE TABLE pending_items (id integer, key_id integer, name text);
CREATE INDEX pending_rebuilt_idx ON pending_items (id);
CREATE INDEX pending_renamed_idx ON pending_items (key_id);
CREATE FUNCTION pending_lookup(integer) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
CREATE FUNCTION pending_control() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
