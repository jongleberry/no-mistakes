CREATE FUNCTION public.external_signature(untracked_routine_types.origin[])
RETURNS integer LANGUAGE SQL AS $$ SELECT 1 $$;
CREATE FUNCTION public.external_result() RETURNS untracked_routine_types.origin
LANGUAGE SQL AS $$ SELECT 'active'::untracked_routine_types.origin $$;
CREATE FUNCTION public.independent_of_external_type() RETURNS integer LANGUAGE SQL RETURN 2;
CREATE VIEW public.external_type_function_view AS SELECT public.external_result() AS value;
DROP TYPE IF EXISTS untracked_routine_types.origin CASCADE;
