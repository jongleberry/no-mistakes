CREATE TABLE public.constructor_source (a integer, b integer);
CREATE VIEW public.expanded_constructor AS
SELECT ROW(source.*) IS NULL AS is_empty FROM public.constructor_source AS source;
CREATE VIEW public.expanded_tuple AS
SELECT (source.*, 0) IS NULL AS is_empty FROM public.constructor_source AS source;
CREATE VIEW public.independent_tuple AS
SELECT (source.a, 0) IS NULL AS is_empty FROM public.constructor_source AS source;
CREATE VIEW public.whole_row_function AS
SELECT pg_catalog.to_jsonb(source.*) AS full_row FROM public.constructor_source AS source;
ALTER TABLE public.constructor_source DROP COLUMN b CASCADE;
