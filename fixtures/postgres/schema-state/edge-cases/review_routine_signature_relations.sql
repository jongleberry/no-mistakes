CREATE FUNCTION public.pos_dep(integer) RETURNS integer LANGUAGE SQL RETURN 1;
CREATE FUNCTION public.pos_call(integer) RETURNS integer LANGUAGE SQL RETURN public.pos_dep($1);
DROP FUNCTION public.pos_dep(integer) CASCADE;

CREATE FUNCTION public.temporal_alias(timestamp) RETURNS integer LANGUAGE SQL RETURN 1;
DROP FUNCTION public.temporal_alias(pg_catalog.timestamp);

CREATE TABLE public.routine_row_type (id integer);
CREATE FUNCTION public.row_argument(public.routine_row_type[]) RETURNS integer LANGUAGE SQL AS 'SELECT 1';
DROP TABLE public.routine_row_type CASCADE;

CREATE TABLE public.insert_destination (id integer);
CREATE FUNCTION public.uses_insert_target() RETURNS void LANGUAGE SQL
BEGIN ATOMIC
    WITH seed AS (SELECT 1 AS id)
    INSERT INTO public.insert_destination SELECT id FROM seed;
END;
DROP TABLE public.insert_destination CASCADE;

CREATE TABLE public.column_scope (x integer, y integer);
CREATE FUNCTION public.overload(integer) RETURNS integer LANGUAGE SQL RETURN 1;
CREATE FUNCTION public.overload(text) RETURNS integer LANGUAGE SQL RETURN 2;
CREATE FUNCTION public.uses_dml_column(x text) RETURNS void LANGUAGE SQL
BEGIN ATOMIC
    UPDATE public.column_scope SET y = public.overload(x);
END;
DROP FUNCTION public.overload(text) CASCADE;
