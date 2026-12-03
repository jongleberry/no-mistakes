CREATE VIEW public.external_row_view AS SELECT NULL::public.external_row AS record;
CREATE VIEW public.later_known_row_view AS SELECT NULL::public.later_known_row AS record;
CREATE VIEW public.later_known_bare_row_view AS SELECT NULL::later_known_row AS record;
CREATE VIEW public.external_builtin_view AS SELECT NULL::integer AS value;
CREATE TABLE IF NOT EXISTS public.later_known_row (id integer);
DROP TABLE public.external_row CASCADE;
DROP TABLE public.later_known_row CASCADE;
