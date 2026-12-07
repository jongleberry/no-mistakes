CREATE INDEX IF NOT EXISTS items_with_a_very_long_index_name_that_postgres_truncates_at_63_beta ON public.items (id);
CREATE INDEX IF NOT EXISTS items_with_a_very_long_index_name_that_postgres_truncates_at_6Y ON public.items (code);
CREATE INDEX IF NOT EXISTS "éééééééééééééééééééééééééééééééaü" ON public.items (note);
