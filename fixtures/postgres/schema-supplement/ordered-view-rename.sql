CREATE TABLE public.widgets (id integer, alternate integer);
CREATE VIEW public.ordered_widgets AS SELECT id FROM public.widgets ORDER BY id;
ALTER VIEW public.ordered_widgets RENAME COLUMN id TO widget_id;
CREATE VIEW public.alias_order AS
    SELECT id AS source_id, alternate AS id FROM public.widgets ORDER BY 1;
CREATE VIEW public.equivalent_alias AS
    SELECT id AS sort_id, alternate AS id FROM public.widgets ORDER BY sort_id;
CREATE VIEW public.random_order AS
    SELECT id, pg_catalog.random() AS first_draw, pg_catalog.random() AS second_draw
    FROM public.widgets ORDER BY 2 LIMIT 1;
CREATE VIEW public.random_order_expression AS
    SELECT id, pg_catalog.random() AS first_draw, pg_catalog.random() AS second_draw
    FROM public.widgets ORDER BY 3 LIMIT 1;
CREATE VIEW public.cast_order AS
    SELECT id::bigint AS sort_id FROM public.widgets ORDER BY sort_id;
CREATE VIEW public.computed_order AS
    SELECT id + 1 AS sort_id FROM public.widgets ORDER BY sort_id;
CREATE VIEW public.repeated_column_order AS
    SELECT id AS first_id, id AS second_id FROM public.widgets ORDER BY 2;
