CREATE TABLE public.accounts (id integer);
CREATE MATERIALIZED VIEW public.legacy_summary AS SELECT id FROM public.accounts;
CREATE MATERIALIZED VIEW public.dropped_summary AS SELECT 1 AS id;
CREATE MATERIALIZED VIEW public.observed_summary AS SELECT 1 AS id;
COMMENT ON MATERIALIZED VIEW public.observed_summary IS NULL;
ALTER TABLE public.accounts RENAME TO account_items;

SELECT pg_catalog.set_config('search_path', 'pub' || 'lic', false);
DROP MATERIALIZED VIEW dropped_summary, observed_summary;
