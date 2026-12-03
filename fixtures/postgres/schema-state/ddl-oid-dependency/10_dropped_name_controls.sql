CREATE TABLE public.removed_default_source (id integer);
CREATE FUNCTION public.nextval() RETURNS integer LANGUAGE sql RETURN 7;
CREATE TABLE public.zero_arg_control (value integer DEFAULT public.nextval());
CREATE TABLE public.database_qualified_text (
    value voucha_tmp_5345_scope_99.pg_catalog.text DEFAULT 'public.removed_default_source'
);
DROP TABLE public.removed_default_source CASCADE;
