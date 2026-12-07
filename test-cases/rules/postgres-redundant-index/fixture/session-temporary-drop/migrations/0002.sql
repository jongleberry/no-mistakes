CREATE INDEX IF NOT EXISTS recreated_idx ON recreated (id);
CREATE INDEX IF NOT EXISTS kept_idx ON public.kept (id);
CREATE INDEX IF NOT EXISTS rolled_idx ON rolled (id);
CREATE INDEX IF NOT EXISTS shadowed_idx ON public.shadowed (id);
