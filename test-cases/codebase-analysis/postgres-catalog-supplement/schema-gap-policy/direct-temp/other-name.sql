SET search_path TO public;
DO $$
BEGIN
  IF current_setting('app.flag', true) = 'on' THEN
    CREATE TEMP TABLE others (id integer);
  END IF;
END $$;
COMMENT ON TABLE items IS 'current inventory';
COMMENT ON COLUMN items.id IS 'identifier';
