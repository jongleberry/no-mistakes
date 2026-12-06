CREATE TABLE view_source (id integer, removed integer);
CREATE VIEW retained_view AS SELECT id AS item FROM view_source;
COMMENT ON VIEW retained_view IS 'Persistent view comment';
CREATE OR REPLACE VIEW retained_view AS SELECT id + 1 AS item FROM view_source;

CREATE TEMP VIEW retained_view AS SELECT 0 AS item;
COMMENT ON VIEW retained_view IS 'Session view comment';
DROP VIEW retained_view RESTRICT;
CREATE TEMP VIEW session_view AS SELECT id FROM view_source;

CREATE VIEW direct_view AS SELECT view_source.id FROM view_source;
CREATE VIEW subquery_view AS
SELECT subject.id FROM view_source subject
WHERE EXISTS (SELECT 1 FROM view_source nested WHERE nested.removed > 0);
CREATE VIEW set_view AS
SELECT id FROM view_source UNION ALL SELECT id FROM view_source;
CREATE VIEW repeated_source_view AS
SELECT left_side.id FROM view_source left_side, view_source right_side
WHERE left_side.id = right_side.id;
CREATE VIEW direct_deleted AS SELECT removed FROM view_source;
CREATE VIEW transitive_deleted AS
SELECT nested.removed FROM view_source subject CROSS JOIN direct_deleted nested;
ALTER TABLE view_source DROP COLUMN removed CASCADE;

CREATE FUNCTION retained_view_callback() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END
$$;
CREATE TRIGGER retain_trigger INSTEAD OF INSERT ON retained_view
  FOR EACH ROW EXECUTE FUNCTION retained_view_callback();
CREATE OR REPLACE VIEW retained_view AS SELECT id + 1 AS item FROM view_source;

CREATE FUNCTION public.abs(input text) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
CREATE VIEW builtin_abs AS SELECT abs(-1) AS value;
DROP FUNCTION public.abs(text) CASCADE;
