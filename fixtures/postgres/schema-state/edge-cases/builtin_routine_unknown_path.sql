CREATE DOMAIN public.text AS pg_catalog.text;
CREATE FUNCTION public.lookup_label(pg_catalog.text) RETURNS integer LANGUAGE SQL RETURN 1;
CREATE FUNCTION public.lookup_label(public.text) RETURNS integer LANGUAGE SQL RETURN 2;

SELECT pg_catalog.set_config('search_path', 'pub' || 'lic', false);
DROP FUNCTION lookup_label(pg_catalog.text);
