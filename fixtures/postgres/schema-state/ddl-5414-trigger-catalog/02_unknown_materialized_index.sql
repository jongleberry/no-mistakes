CREATE TABLE materialized_source (id int);
CREATE FUNCTION index_key(int) RETURNS int LANGUAGE sql IMMUTABLE AS 'SELECT $1 + 1';
CREATE MATERIALIZED VIEW indexed_view AS SELECT id FROM materialized_source;
CREATE INDEX dependent_mv_index ON indexed_view (index_key(id));
DROP FUNCTION public.index_key(int) CASCADE;
