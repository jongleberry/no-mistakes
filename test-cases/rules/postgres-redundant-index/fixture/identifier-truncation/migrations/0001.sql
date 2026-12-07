CREATE TABLE public.items (id integer, code integer, note integer);
CREATE INDEX items_with_a_very_long_index_name_that_postgres_truncates_at_63_alpha ON public.items (id);
CREATE INDEX items_with_a_very_long_index_name_that_postgres_truncates_at_6X ON public.items (code);
CREATE INDEX "éééééééééééééééééééééééééééééééaé" ON public.items (note);
