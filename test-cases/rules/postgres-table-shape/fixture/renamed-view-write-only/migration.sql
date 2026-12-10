CREATE TABLE public.widgets (id integer, payload text);
CREATE VIEW public.grouped_widgets AS SELECT id FROM public.widgets GROUP BY id;
ALTER VIEW public.grouped_widgets RENAME COLUMN id TO widget_id;
CREATE MATERIALIZED VIEW public.grouped_widget_totals AS SELECT id FROM public.widgets GROUP BY id;
ALTER MATERIALIZED VIEW public.grouped_widget_totals RENAME COLUMN id TO widget_id;
