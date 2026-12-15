CREATE TABLE public.items (active boolean);
DO $$ BEGIN
  IF current_setting('app.flag', true) = 'on' THEN
    CREATE TEMP TABLE items (active integer);
  END IF;
END $$;
COMMENT ON TABLE items IS 'possible';
COMMENT ON COLUMN items.active IS 'possible';
COMMENT ON COLUMN public.items.active IS 'confirmed';
