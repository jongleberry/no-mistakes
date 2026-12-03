CREATE TABLE public.routine_column_source (removed integer, survivor integer);
CREATE TABLE public.routine_column_unrelated (id integer);

CREATE FUNCTION public.read_removed_column() RETURNS integer LANGUAGE sql
BEGIN ATOMIC
    SELECT removed FROM public.routine_column_source;
END;
CREATE FUNCTION public.read_surviving_column() RETURNS integer LANGUAGE sql
BEGIN ATOMIC
    SELECT survivor FROM public.routine_column_source;
END;
CREATE FUNCTION public.read_removed_indirectly() RETURNS integer LANGUAGE sql
RETURN public.read_removed_column();
CREATE FUNCTION public.read_unrelated_column() RETURNS integer LANGUAGE sql
BEGIN ATOMIC
    SELECT id FROM public.routine_column_unrelated;
END;
CREATE FUNCTION public.read_at_runtime() RETURNS integer LANGUAGE sql
AS $$ SELECT removed FROM public.routine_column_source $$;
CREATE VIEW public.routine_column_dependent_view AS SELECT public.read_removed_indirectly() AS result;
