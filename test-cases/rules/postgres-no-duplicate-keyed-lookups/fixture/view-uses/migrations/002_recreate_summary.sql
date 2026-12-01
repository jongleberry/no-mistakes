DROP VIEW view_summary;
CREATE MATERIALIZED VIEW view_summary AS SELECT id, display_name, enabled FROM ordinary_people;
