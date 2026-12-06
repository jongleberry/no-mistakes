CREATE TABLE public.projection_source (id integer, marker integer);
CREATE TABLE public.projection_extra (extra integer);
CREATE VIEW public.projection_qualified AS
SELECT public.projection_source.* FROM public.projection_source;
CREATE VIEW public.projection_table_arm AS TABLE projection_source;
CREATE VIEW public.projection_multiple_sources AS
SELECT source.*, extra.extra
FROM public.projection_source AS source, public.projection_extra AS extra;
CREATE VIEW public.projection_external_qualified AS TABLE public.projection_external;
CREATE VIEW public.projection_external_bare AS TABLE projection_external;
ALTER TABLE public.projection_source ADD COLUMN added_later integer;
