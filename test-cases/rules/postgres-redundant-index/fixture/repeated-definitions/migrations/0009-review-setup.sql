CREATE SCHEMA archive;
CREATE SCHEMA tenant;
CREATE TABLE public.name_match_table (id integer);
CREATE INDEX name_match_idx ON public.name_match_table (id);
CREATE FUNCTION public.name_match() RETURNS int LANGUAGE sql AS $$ SELECT 1 $$;
CREATE FUNCTION custom_drop(public.status) RETURNS int LANGUAGE sql AS $$ SELECT 1 $$;
CREATE FUNCTION bit_signature(bit(4)) RETURNS int LANGUAGE sql AS $$ SELECT 1 $$;
CREATE FUNCTION catalog_uuid(uuid, uuid[], uuid[][]) RETURNS int LANGUAGE sql AS $$ SELECT 1 $$;
CREATE FUNCTION fixture_db.public.unknown_catalog() RETURNS int LANGUAGE sql AS $$ SELECT 1 $$;
