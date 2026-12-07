CREATE TABLE public.late_same_name (label text);
CREATE FUNCTION public.late_same_name() RETURNS TABLE (value integer)
LANGUAGE sql RETURN 42;
CREATE TABLE public.late_update_target (id integer);
CREATE FUNCTION public.late_update_from() RETURNS void LANGUAGE sql
BEGIN ATOMIC
    UPDATE public.late_update_target SET id = source.value
    FROM public.late_same_name() AS source;
END;
DROP TABLE public.late_same_name CASCADE;
