CREATE MATERIALIZED VIEW qualified_filter AS
  SELECT count(*) FILTER (WHERE extensions.is_active(active)) AS total
  FROM public.external_widgets WHERE id > 0;
CREATE UNIQUE INDEX qualified_filter_total ON qualified_filter (total);
