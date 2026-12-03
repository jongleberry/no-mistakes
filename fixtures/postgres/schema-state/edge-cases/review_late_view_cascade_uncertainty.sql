CREATE TABLE public.view_join_source (dropped integer);
CREATE TABLE public.view_join_other (retained integer);
CREATE VIEW public.recreatable_join AS
SELECT source.dropped AS value
FROM public.view_join_source AS source JOIN public.view_join_other AS other ON true;
COMMENT ON VIEW public.recreatable_join IS 'comment belongs to the old view';
CREATE VIEW public.recreatable_join_child AS SELECT value FROM public.recreatable_join;
ALTER TABLE public.view_join_source DROP COLUMN dropped CASCADE;
CREATE VIEW public.recreatable_join AS SELECT 42 AS value;

CREATE TABLE public.before_replacement_source (id integer);
CREATE TABLE public.after_replacement_source (id integer);
CREATE VIEW public.incomplete_replacement AS SELECT id FROM public.before_replacement_source;
SELECT pg_catalog.set_config('search_path', 'pub' || 'lic', false);
CREATE OR REPLACE VIEW public.incomplete_replacement AS SELECT id FROM after_replacement_source;
CREATE VIEW public.incomplete_replacement_child AS SELECT id FROM public.incomplete_replacement;
DROP TABLE public.after_replacement_source CASCADE;

CREATE VIEW public.signature_view AS SELECT 1 AS id;
CREATE FUNCTION public.depends_on_view_signature() RETURNS SETOF public.signature_view
LANGUAGE SQL AS $$ SELECT * FROM public.signature_view $$;
CREATE FUNCTION public.independent_of_view_signature() RETURNS integer LANGUAGE SQL RETURN 2;
DROP VIEW signature_view CASCADE;
