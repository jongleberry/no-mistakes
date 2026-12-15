CREATE SCHEMA app;
CREATE DOMAIN app.float8 AS real;
CREATE TABLE public.measurements (id bigint NOT NULL, score double precision NOT NULL);
SET search_path = app, pg_catalog, public;
CREATE INDEX explicit_cast_idx ON public.measurements (id) WHERE score > '0.1'::float8;
RESET search_path;
CREATE MATERIALIZED VIEW public.results AS SELECT id FROM public.measurements;
CREATE INDEX results_id ON public.results (id);
