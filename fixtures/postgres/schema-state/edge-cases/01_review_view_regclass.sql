CREATE TABLE public.linked_regclass_table (id integer);
CREATE VIEW public.cast_regclass_view AS
SELECT 'public.linked_regclass_table'::pg_catalog.regclass AS relation_id;
CREATE VIEW public.typed_regclass_view AS
SELECT regclass 'public.linked_regclass_table' AS relation_id;
CREATE VIEW public.bare_regclass_view AS
SELECT 'linked_regclass_table'::regclass AS relation_id;
CREATE VIEW public.indirect_regclass_view AS SELECT relation_id FROM public.typed_regclass_view;
CREATE VIEW public.null_regclass_view AS SELECT NULL::regclass AS relation_id;
CREATE VIEW public.untracked_regclass_view AS SELECT 'public.external_regclass_table'::regclass AS relation_id;
CREATE VIEW public.numeric_regclass_view AS SELECT 0::regclass AS relation_id;
CREATE TABLE public."-" (id integer);
CREATE VIEW public.no_object_regclass_view AS SELECT '-'::regclass AS relation_id;
CREATE VIEW public.quoted_dash_regclass_view AS SELECT 'public."-"'::regclass AS relation_id;
