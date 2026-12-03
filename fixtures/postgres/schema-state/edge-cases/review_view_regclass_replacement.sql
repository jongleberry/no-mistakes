CREATE TABLE public.original_regclass_target (id integer);
CREATE TABLE public.changed_regclass_target (id integer);
CREATE VIEW public.replaceable_regclass_view AS
SELECT 'public.original_regclass_target'::regclass AS relation_id;
CREATE VIEW public.replaceable_regclass_child AS
SELECT relation_id FROM public.replaceable_regclass_view;

SELECT pg_catalog.set_config('search_path', 'pub' || 'lic', false);
CREATE OR REPLACE VIEW public.replaceable_regclass_view AS
SELECT 'changed_regclass_target'::regclass AS relation_id;
DROP TABLE public.original_regclass_target CASCADE;
