CREATE TABLE alias_source (id integer, label text);
CREATE VIEW aliased_view ("ExternalId") AS SELECT id, label FROM alias_source;
CREATE MATERIALIZED VIEW sorted_alias_view ("ExternalId") AS
  SELECT id AS original_id, label FROM alias_source ORDER BY original_id;
CREATE VIEW expression_alias_view (value) AS SELECT 1 ORDER BY 1;

CREATE TABLE renamed_source (id integer, label text);
CREATE VIEW affected_view (exposed_id) AS SELECT id FROM renamed_source;
CREATE VIEW unaffected_view AS SELECT label FROM renamed_source;
CREATE VIEW complex_view AS SELECT id FROM renamed_source ORDER BY id;
ALTER TABLE renamed_source RENAME COLUMN id TO new_id;

CREATE FUNCTION source_rows() RETURNS SETOF integer LANGUAGE sql AS $$ SELECT 1 $$;
CREATE VIEW function_view AS SELECT * FROM public.source_rows();
CREATE MATERIALIZED VIEW lateral_function_view AS
  SELECT item FROM alias_source CROSS JOIN LATERAL public.source_rows() AS result(item);
CREATE VIEW nested_function_view AS SELECT * FROM function_view;
DROP FUNCTION source_rows() CASCADE;
