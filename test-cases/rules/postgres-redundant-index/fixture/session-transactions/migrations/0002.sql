CREATE INDEX IF NOT EXISTS items_restored_idx ON public.items (a);
CREATE INDEX IF NOT EXISTS items_discarded_idx ON public.items (b);
CREATE INDEX IF NOT EXISTS items_saved_idx ON public.items (c);
CREATE INDEX IF NOT EXISTS items_undone_idx ON public.items (d);
