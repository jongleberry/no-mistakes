CREATE MATERIALIZED VIEW public.legacy_view AS SELECT 1 AS id;
CREATE UNIQUE INDEX legacy_view_id_idx ON public.legacy_view (id);
