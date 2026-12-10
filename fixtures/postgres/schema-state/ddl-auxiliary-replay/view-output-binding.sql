CREATE TYPE public.text AS ENUM ('active');
CREATE TABLE public.widgets (id integer);
CREATE MATERIALIZED VIEW public.catalog_cast AS
    SELECT 'active'::text AS status;

SET search_path = public, pg_catalog;
CREATE MATERIALIZED VIEW public.shadowed_cast AS
    SELECT 'active'::text AS status;
CREATE MATERIALIZED VIEW public.application_cast AS
    SELECT 'active'::public.text AS status;
CREATE MATERIALIZED VIEW public.fixed_casts AS
    SELECT id::integer AS id, '{}'::integer[] AS items FROM public.widgets;
CREATE MATERIALIZED VIEW public.renamed_output AS SELECT id FROM public.widgets;
ALTER MATERIALIZED VIEW public.renamed_output RENAME COLUMN id TO widget_id;
