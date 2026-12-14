SET search_path TO public;
DO $$
BEGIN
  IF current_setting('app.flag', true) = 'on' THEN NULL; ELSE
    CREATE TEMP TABLE items (id integer);
  END IF;
END $$;
COMMENT ON TABLE items IS 'current inventory';
COMMENT ON COLUMN items.id IS 'identifier';
