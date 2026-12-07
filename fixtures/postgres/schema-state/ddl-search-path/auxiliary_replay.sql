CREATE SCHEMA first_state;
CREATE SCHEMA second_state;

CREATE TABLE first_state.items (id integer) PARTITION BY RANGE (id);
CREATE TABLE second_state.items (id integer);
CREATE INDEX lookup_idx ON first_state.items (id);
CREATE INDEX lookup_idx ON second_state.items (id);
CREATE SEQUENCE first_state.numbering;
CREATE SEQUENCE second_state.numbering;
CREATE TYPE first_state.category AS ENUM ('a', 'b');
CREATE FUNCTION first_state.score(value integer) RETURNS integer LANGUAGE sql AS $$ SELECT value $$;
CREATE FUNCTION first_state.score(value text) RETURNS text LANGUAGE sql AS $$ SELECT value $$;

SET search_path TO second_state, first_state, public;
COMMENT ON INDEX first_state.lookup_idx IS 'First index';
COMMENT ON INDEX lookup_idx IS 'Visible index';
COMMENT ON SEQUENCE first_state.numbering IS 'First sequence';
COMMENT ON SEQUENCE numbering IS 'Visible sequence';
COMMENT ON SEQUENCE first_state.numbering IS NULL;
COMMENT ON TYPE first_state.category IS 'Categories';
COMMENT ON FUNCTION first_state.score(integer) IS 'Scores an integer';
COMMENT ON FUNCTION first_state.score(text) IS 'Scores text';
COMMENT ON FUNCTION first_state.score(text) IS NULL;

CREATE FUNCTION first_state.audit() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END;
$$;

CREATE TRIGGER remove_row AFTER INSERT ON first_state.items FOR EACH ROW EXECUTE FUNCTION first_state.audit();
CREATE TRIGGER keep_row AFTER INSERT ON first_state.items FOR EACH ROW EXECUTE FUNCTION first_state.audit();
CREATE TRIGGER remove_statement AFTER INSERT ON first_state.items FOR EACH STATEMENT EXECUTE FUNCTION first_state.audit();
CREATE TABLE first_state.items_child PARTITION OF first_state.items DEFAULT;
DROP TRIGGER remove_row ON first_state.items;
DROP TRIGGER remove_statement ON first_state.items;
DROP TRIGGER IF EXISTS missing ON first_state.items;
DROP TRIGGER IF EXISTS missing ON first_state.missing;
ALTER TABLE IF EXISTS first_state.missing ENABLE ROW LEVEL SECURITY;
