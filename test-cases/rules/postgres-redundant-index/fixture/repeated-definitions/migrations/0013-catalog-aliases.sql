CREATE OR REPLACE FUNCTION catalog_uuid(pg_catalog.uuid, pg_catalog._uuid, _uuid) RETURNS int LANGUAGE sql AS $$ SELECT 2 $$;
CREATE MATERIALIZED VIEW public.review_mv AS SELECT 1 AS id;
CREATE INDEX review_mv_idx ON public.review_mv (id);
CREATE VIEW public.review_view AS SELECT 1 AS id;
