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
CREATE MATERIALIZED VIEW public.batch_math (key_id) AS
    SELECT b.batch_id + 1 FROM public.batches AS b GROUP BY b.batch_id + 1;
CREATE UNIQUE INDEX batch_math_id ON public.batch_math (key_id);
CREATE MATERIALIZED VIEW public.batch_ordinal (key_id) AS
    SELECT b.batch_id + 1 FROM public.batches AS b GROUP BY 1;
CREATE UNIQUE INDEX batch_ordinal_id ON public.batch_ordinal (key_id);
CREATE MATERIALIZED VIEW public.batch_math_first (key_id, flag) AS
    SELECT b.batch_id + 1, b.active AS label FROM public.batches AS b GROUP BY b.batch_id + 1, label;
CREATE MATERIALIZED VIEW public.batch_alias_first (key_id, flag) AS
    SELECT b.batch_id + 1, b.active AS label FROM public.batches AS b GROUP BY label, b.batch_id + 1;
CREATE MATERIALIZED VIEW public.batch_rollup (key_id) AS
    SELECT batch_id AS label FROM public.batches GROUP BY ROLLUP (label);
CREATE MATERIALIZED VIEW public.batch_cube (key_id) AS
    SELECT batch_id AS label FROM public.batches GROUP BY CUBE (label);
CREATE MATERIALIZED VIEW public.batch_sets (key_id) AS
    SELECT batch_id AS label FROM public.batches GROUP BY GROUPING SETS ((label), ());
CREATE UNIQUE INDEX batch_math_first_id ON public.batch_math_first (key_id, flag);
CREATE UNIQUE INDEX batch_alias_first_id ON public.batch_alias_first (key_id, flag);
CREATE UNIQUE INDEX batch_rollup_id ON public.batch_rollup (key_id);
CREATE UNIQUE INDEX batch_cube_id ON public.batch_cube (key_id);
CREATE UNIQUE INDEX batch_sets_id ON public.batch_sets (key_id);
