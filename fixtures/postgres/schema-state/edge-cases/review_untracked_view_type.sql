-- The baseline supplies public.external_mood.
CREATE VIEW public.external_type_view AS SELECT 'ok'::public.external_mood AS mood;
CREATE VIEW public.external_type_dependent AS SELECT mood FROM public.external_type_view;
CREATE VIEW public.unrelated_type_view AS SELECT 1 AS id;
DROP TYPE IF EXISTS public.external_mood CASCADE;
