CREATE DOMAIN public.text AS pg_catalog.text;
SET search_path TO public, pg_catalog;
CREATE TABLE public.labels (
  raw pg_catalog.text,
  builtin_label pg_catalog.text GENERATED ALWAYS AS (raw::pg_catalog.text) STORED,
  domain_label pg_catalog.text GENERATED ALWAYS AS ((raw::text)::pg_catalog.text) STORED
);
CREATE FUNCTION public.label(pg_catalog.text) RETURNS integer LANGUAGE SQL RETURN 1;
CREATE FUNCTION public.label(public.text) RETURNS integer LANGUAGE SQL RETURN 2;
ALTER FUNCTION public.label(pg_catalog.text) RENAME TO builtin_label;
