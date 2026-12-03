CREATE TABLE public.items (id integer);
COMMENT ON TABLE public.items IS 'table information';
COMMENT ON COLUMN public.items.id IS 'column information';
COMMENT ON TABLE public.external_items IS 'defined outside these migrations';
COMMENT ON COLUMN public.external_items.id IS 'defined outside these migrations';
COMMENT ON COLUMN public.items.external_column IS 'defined outside these migrations';
