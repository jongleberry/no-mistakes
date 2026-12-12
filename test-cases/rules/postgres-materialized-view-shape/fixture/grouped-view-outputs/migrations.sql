CREATE TABLE public.batches (batch_id integer, active boolean);
CREATE MATERIALIZED VIEW public.batch_keys (key_id, total) AS
    SELECT b.batch_id, count(*) FILTER (WHERE b.active)
    FROM public.batches AS b GROUP BY b.batch_id;
CREATE UNIQUE INDEX batch_keys_id ON public.batch_keys (key_id);
CREATE MATERIALIZED VIEW public.batch_labels (label_id) AS
    SELECT batch_id AS label FROM public.batches GROUP BY label;
CREATE UNIQUE INDEX batch_labels_id ON public.batch_labels (label_id);
CREATE MATERIALIZED VIEW public.batch_totals (batch_id, total) AS
    SELECT batch_id, count(*) FROM public.batches GROUP BY batch_id;
CREATE UNIQUE INDEX batch_totals_id ON public.batch_totals (batch_id);
CREATE MATERIALIZED VIEW public.batch_positions (key_id) AS
    SELECT batch_id FROM public.batches GROUP BY 1;
CREATE UNIQUE INDEX batch_positions_id ON public.batch_positions (key_id);
