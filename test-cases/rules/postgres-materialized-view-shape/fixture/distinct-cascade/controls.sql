CREATE MATERIALIZED VIEW public.missing AS SELECT 1 AS id;
CREATE MATERIALIZED VIEW public.null_test AS SELECT 1 AS id;
CREATE UNIQUE INDEX null_id ON public.null_test (id);
CREATE INDEX null_partial ON public.null_test (id) WHERE id IS DISTINCT FROM (NULL) AND NULL IS NOT DISTINCT FROM id;
