CREATE TABLE public.projection_input (id integer, label text);
CREATE TABLE public.projection_other (rank integer);
CREATE TABLE public.projection_empty ();
CREATE VIEW public.view_duplicate_label (first_output, second_output) AS
    SELECT id AS repeated, id AS repeated FROM public.projection_input ORDER BY repeated;
CREATE VIEW public.view_implicit_order (first_output, second_output) AS
    SELECT id + 1, label AS order_label FROM public.projection_input ORDER BY order_label;
CREATE VIEW public.view_multiple_sources AS
    SELECT * FROM public.projection_input, public.projection_other;
CREATE VIEW public.view_empty_source AS SELECT * FROM public.projection_empty;
CREATE FUNCTION public.describe_array(amount pg_catalog._int4) RETURNS integer
    LANGUAGE sql RETURN pg_catalog.cardinality(amount);
COMMENT ON FUNCTION public.describe_array(integer[][]) IS 'same array identity';
