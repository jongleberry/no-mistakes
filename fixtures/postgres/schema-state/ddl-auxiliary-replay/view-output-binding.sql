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
    SELECT id::integer AS id, '{}'::integer[] AS items, id::varchar AS label FROM public.widgets;
CREATE MATERIALIZED VIEW public.renamed_output AS SELECT id FROM public.widgets ORDER BY id;
ALTER MATERIALIZED VIEW public.renamed_output RENAME COLUMN id TO widget_id;
CREATE VIEW public.renamed_grouped AS SELECT id FROM public.widgets GROUP BY id;
ALTER VIEW public.renamed_grouped RENAME COLUMN id TO widget_id;
CREATE VIEW public.renamed_computed AS SELECT id + 1 AS id FROM public.widgets;
ALTER VIEW public.renamed_computed RENAME COLUMN id TO widget_id;
CREATE VIEW public.renamed_union AS
    SELECT id FROM public.widgets UNION ALL SELECT id FROM public.widgets;
ALTER VIEW public.renamed_union RENAME COLUMN id TO widget_id;
CREATE VIEW public.renamed_unbound AS SELECT abs(id) AS id FROM public.widgets;
ALTER VIEW public.renamed_unbound RENAME COLUMN id TO widget_id;
CREATE VIEW public.ambiguous_source AS
    WITH s AS (SELECT id AS repeated, id AS repeated, id AS distinct_id FROM public.widgets)
    SELECT distinct_id FROM s;

RESET search_path;
CREATE TYPE pg_temp.text AS ENUM ('active');
CREATE MATERIALIZED VIEW public.temp_shadowed_cast AS
    SELECT 'active'::text AS status;

CREATE TABLE public.pg_class (oid uuid);
SET search_path = public;
CREATE VIEW public.system_oid AS
    WITH source AS (SELECT oid FROM pg_class)
    SELECT oid FROM source;
CREATE VIEW public.qualified_application_oid AS SELECT oid FROM public.pg_class;
SET search_path = public, pg_catalog;
CREATE VIEW public.application_oid_first AS SELECT oid FROM pg_class;
