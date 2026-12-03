CREATE SCHEMA routine_archive;
CREATE FUNCTION routine_archive.different_count(input integer) RETURNS SETOF integer
  LANGUAGE sql AS $$ SELECT input UNION ALL SELECT input $$;
CREATE FUNCTION public.different_count(input integer) RETURNS integer
  LANGUAGE sql AS $$ SELECT input $$;
SET search_path TO routine_archive, public;
CREATE VIEW public.unqualified_call AS SELECT different_count(1) AS item;
CREATE VIEW public.qualified_call AS SELECT routine_archive.different_count(1) AS item;
RESET search_path;
