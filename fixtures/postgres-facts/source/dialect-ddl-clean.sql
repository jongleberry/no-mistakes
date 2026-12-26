CREATE MATERIALIZED VIEW fern_view AS SELECT id FROM fern_seed;
ALTER TABLE fern_root ADD COLUMN bloom integer;
ALTER TABLE fern_root DROP COLUMN bloom;
