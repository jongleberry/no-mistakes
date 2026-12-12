CREATE TABLE public.parcels (id integer, ready boolean);
CREATE MATERIALIZED VIEW public.totals AS
    WITH batch AS (SELECT * FROM public.parcels)
    SELECT count(*) FILTER (WHERE ready) AS total FROM batch;
CREATE UNIQUE INDEX totals_idx ON public.totals (total);
CREATE VIEW public.reviewed AS
    SELECT count(*) FILTER (WHERE checks.accepts(id)) AS total FROM public.parcels;
CREATE MATERIALIZED VIEW public.summary AS SELECT total FROM public.reviewed;
CREATE UNIQUE INDEX summary_idx ON public.summary (total);
CREATE MATERIALIZED VIEW public.pending AS
    WITH batch AS (SELECT p.* FROM public.parcels p JOIN public.parcels q USING (id))
    SELECT id FROM batch;
CREATE UNIQUE INDEX pending_idx ON public.pending (id);
