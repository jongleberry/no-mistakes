CREATE DOMAIN public.tone_code AS text;
CREATE DOMAIN public.tone_label AS public.tone_code;
CREATE TABLE public.spare (id integer);
CREATE INDEX tone_code ON public.spare (id);
CREATE VIEW public.spare_view AS SELECT id FROM public.spare;
CREATE DOMAIN public.spare_value AS public.spare_view;
CREATE VIEW public.standalone_view AS SELECT 1 AS id;
CREATE DOMAIN public.standalone_value AS public.standalone_view;
CREATE TABLE public.samples (
    "remainingValue" public.tone_label,
    "removedViewValue" public.spare_value,
    "removedStandaloneValue" public.standalone_value
);
DROP TABLE public.spare CASCADE;
DROP VIEW public.standalone_view CASCADE;
