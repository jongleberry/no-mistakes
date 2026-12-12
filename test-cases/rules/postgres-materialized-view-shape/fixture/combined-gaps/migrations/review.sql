CREATE TABLE public.shipments (id integer);
CREATE VIEW public.inspected AS
    SELECT s.* FROM public.shipments s JOIN public.shipments t USING (id)
    WHERE checks.accepts(s.id);
CREATE MATERIALIZED VIEW public.queue AS SELECT id FROM public.inspected;
CREATE UNIQUE INDEX queue_id ON public.queue (id);
