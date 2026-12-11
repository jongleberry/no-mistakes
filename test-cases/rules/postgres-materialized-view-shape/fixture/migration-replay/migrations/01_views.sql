CREATE TABLE widgets (id integer PRIMARY KEY, active boolean);
CREATE VIEW active_widgets AS SELECT id FROM widgets WHERE active;

CREATE MATERIALIZED VIEW rebuilt AS SELECT active FROM widgets;
DROP MATERIALIZED VIEW IF EXISTS rebuilt;
CREATE MATERIALIZED VIEW rebuilt AS SELECT id FROM widgets;
CREATE UNIQUE INDEX rebuilt_id ON rebuilt (id);

CREATE MATERIALIZED VIEW cte_widgets AS
  WITH source AS (SELECT id FROM widgets)
  SELECT id FROM source;
CREATE UNIQUE INDEX cte_widgets_id ON cte_widgets (id);

CREATE MATERIALIZED VIEW over_view AS SELECT id FROM active_widgets;
CREATE UNIQUE INDEX over_view_id ON over_view (id);

CREATE MATERIALIZED VIEW cast_widgets AS SELECT id::bigint AS id FROM widgets;
CREATE UNIQUE INDEX cast_widgets_id ON cast_widgets (id);

CREATE MATERIALIZED VIEW filtered AS
  SELECT count(*) FILTER (WHERE active) AS total FROM widgets;
CREATE UNIQUE INDEX filtered_total ON filtered (total);

CREATE MATERIALIZED VIEW combined AS
  WITH source AS (SELECT id FROM active_widgets)
  SELECT count(*) FILTER (WHERE id > 0)::integer AS total FROM source;
CREATE UNIQUE INDEX combined_total ON combined (total);

CREATE MATERIALIZED VIEW unresolved_function AS SELECT abs(id) AS magnitude FROM widgets;
CREATE UNIQUE INDEX unresolved_function_id ON unresolved_function (magnitude);

SET search_path = public, pg_catalog;
CREATE MATERIALIZED VIEW uncertain_count AS SELECT count(*) AS total FROM widgets;
CREATE UNIQUE INDEX uncertain_count_total ON uncertain_count (total);
CREATE MATERIALIZED VIEW explicit_count AS SELECT pg_catalog.count(*) AS total FROM widgets;
CREATE UNIQUE INDEX explicit_count_total ON explicit_count (total);
