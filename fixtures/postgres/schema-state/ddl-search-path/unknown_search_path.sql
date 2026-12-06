CREATE SCHEMA path_case;
CREATE TABLE path_case.parent (id integer PRIMARY KEY);
CREATE TABLE path_case.subject (id integer);
CREATE TABLE path_case.partition_root (id integer) PARTITION BY RANGE (id);
CREATE FUNCTION path_case.audit() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END;
$$;

SELECT pg_catalog.set_config('search_path', 'path_case' || ',public', false);

CREATE TYPE path_case.state AS ENUM ('pending');
ALTER TYPE path_case.state ADD VALUE 'done';
CREATE FUNCTION path_case.answer() RETURNS integer LANGUAGE sql AS $$ SELECT 42 $$;
CREATE VIEW path_case.known_view AS SELECT id, path_case.answer() AS answer FROM path_case.parent;
CREATE VIEW path_case.dropped_view AS SELECT id FROM path_case.parent;
DROP VIEW path_case.dropped_view;
CREATE TABLE path_case.known_copy (LIKE path_case.parent);
CREATE TABLE path_case.known_inherited () INHERITS (path_case.parent);
CREATE TABLE path_case.known_partition PARTITION OF path_case.partition_root FOR VALUES FROM (0) TO (10);
CREATE TABLE path_case.known_fk (parent_id integer REFERENCES path_case.parent (id));
ALTER TABLE path_case.subject ADD COLUMN known_fk integer REFERENCES path_case.parent (id);
ALTER TABLE path_case.subject ADD CONSTRAINT known_other_fk FOREIGN KEY (id) REFERENCES path_case.parent (id);
CREATE TRIGGER known_trigger AFTER INSERT ON path_case.subject FOR EACH ROW EXECUTE FUNCTION path_case.audit();

CREATE TYPE dynamic_state AS ENUM ('pending');
CREATE FUNCTION dynamic_answer() RETURNS integer LANGUAGE sql AS $$ SELECT 24 $$;
CREATE VIEW path_case.unknown_view AS SELECT id FROM parent;
CREATE VIEW path_case.unknown_expression_view AS SELECT answer() AS answer;
CREATE TABLE path_case.unknown_copy (LIKE parent);
CREATE TABLE path_case.unknown_inherited () INHERITS (parent);
CREATE TABLE path_case.unknown_partition PARTITION OF partition_root FOR VALUES FROM (10) TO (20);
CREATE TABLE path_case.unknown_fk (parent_id integer REFERENCES parent (id));
ALTER TABLE path_case.subject ADD COLUMN unknown_fk integer REFERENCES parent (id);
ALTER TABLE path_case.subject ADD CONSTRAINT unknown_other_fk FOREIGN KEY (id) REFERENCES parent (id);
CREATE TRIGGER unknown_trigger AFTER INSERT ON path_case.subject FOR EACH ROW EXECUTE FUNCTION audit();
CREATE CONSTRAINT TRIGGER unknown_constraint_trigger AFTER INSERT ON path_case.subject
  FROM parent FOR EACH ROW EXECUTE FUNCTION path_case.audit();
DROP TRIGGER unknown_trigger ON subject;
DROP VIEW unknown_view;
DROP FUNCTION dynamic_answer();
DROP TYPE dynamic_state;
COMMENT ON TYPE state IS 'Requires name lookup';

RESET search_path;
COMMENT ON TYPE path_case.state IS 'Fully qualified';
CREATE TABLE path_case.after_reset (id integer);
