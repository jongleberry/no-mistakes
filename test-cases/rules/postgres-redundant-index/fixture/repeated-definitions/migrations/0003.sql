CREATE VIEW cascade_view AS SELECT id FROM events;
CREATE FUNCTION view_dependent(cascade_view) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
DROP VIEW cascade_view CASCADE;
CREATE VIEW cascade_view AS SELECT id FROM events;
CREATE FUNCTION view_dependent(cascade_view) RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;

CREATE EXTENSION pg_trgm;
CREATE TABLE articles (title text);
CREATE INDEX articles_search ON articles USING gin (title gin_trgm_ops);
DROP EXTENSION pg_trgm CASCADE;
CREATE EXTENSION pg_trgm;
CREATE INDEX articles_search ON articles USING gin (title gin_trgm_ops);
