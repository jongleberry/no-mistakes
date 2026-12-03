CREATE TABLE public.rename_view_source (id integer PRIMARY KEY);
CREATE VIEW public.active_items AS SELECT id FROM public.rename_view_source;
CREATE VIEW public.active_items_descendant AS SELECT id FROM public.active_items;
CREATE MATERIALIZED VIEW public.materialized_items AS SELECT id FROM public.rename_view_source;
CREATE UNIQUE INDEX materialized_items_key ON public.materialized_items (id);
COMMENT ON VIEW public.active_items IS 'original';
ALTER VIEW IF EXISTS public.missing_items RENAME TO never_created;
ALTER VIEW public.active_items RENAME TO current_items;
ALTER MATERIALIZED VIEW public.materialized_items RENAME TO current_materialized_items;
