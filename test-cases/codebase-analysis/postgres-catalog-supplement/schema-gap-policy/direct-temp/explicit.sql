SET search_path TO public;
DO $$
BEGIN
  IF current_setting('app.flag', true) = 'on' THEN
    CREATE TEMP TABLE items (id integer);
  END IF;
END $$;
COMMENT ON TABLE public.items IS 'current inventory';
COMMENT ON COLUMN public.items.id IS 'identifier';
