CREATE TYPE public.body_cast_mood AS ENUM ('idle');
CREATE FUNCTION public.cast_enum_body() RETURNS text LANGUAGE sql RETURN 'idle'::public.body_cast_mood::text;
CREATE FUNCTION public.cast_enum_string() RETURNS text LANGUAGE sql AS $$ SELECT 'idle'::public.body_cast_mood::text $$;
DROP TYPE public.body_cast_mood CASCADE;

CREATE TABLE public.body_cast_table (id integer);
CREATE FUNCTION public.cast_row_body() RETURNS text LANGUAGE sql RETURN '(1)'::public.body_cast_table::text;
CREATE FUNCTION public.cast_regclass_body() RETURNS regclass LANGUAGE sql RETURN 'public.body_cast_table'::pg_catalog.regclass;
CREATE FUNCTION public.typed_regclass_body() RETURNS regclass LANGUAGE sql RETURN regclass 'public.body_cast_table';
CREATE FUNCTION public.cast_regclass_string() RETURNS regclass LANGUAGE sql AS $$ SELECT 'public.body_cast_table'::regclass $$;
DROP TABLE public.body_cast_table CASCADE;
