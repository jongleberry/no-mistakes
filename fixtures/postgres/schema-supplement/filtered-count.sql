CREATE TABLE public.widgets (active boolean);
CREATE MATERIALIZED VIEW public.widget_totals AS
    SELECT count(*) FILTER (WHERE active) AS total FROM public.widgets;
