CREATE VIEW public.policy_source AS SELECT 1 AS id;
CREATE VIEW public.policy_derived AS SELECT id FROM public.policy_source;
CREATE TABLE public.restricted_rows (id integer);
CREATE TABLE public.unrelated_rows (id integer);
CREATE POLICY through_view ON public.restricted_rows USING (
    EXISTS (SELECT 1 FROM public.policy_derived WHERE policy_derived.id = restricted_rows.id)
);
CREATE POLICY independent ON public.unrelated_rows USING (id > 0);
SELECT pg_catalog.set_config('search_path', 'pub' || 'lic', false);
DROP VIEW policy_source CASCADE;
