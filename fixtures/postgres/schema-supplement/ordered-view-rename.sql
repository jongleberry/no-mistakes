CREATE TABLE public.widgets (id integer, alternate integer);
CREATE VIEW public.ordered_widgets AS SELECT id FROM public.widgets ORDER BY id;
ALTER VIEW public.ordered_widgets RENAME COLUMN id TO widget_id;
CREATE VIEW public.alias_order AS
    SELECT id AS source_id, alternate AS id FROM public.widgets ORDER BY 1;
