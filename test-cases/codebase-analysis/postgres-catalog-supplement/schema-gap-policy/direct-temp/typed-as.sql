SET search_path TO public;
DO $$
BEGIN
  IF current_setting('app.flag', true) = 'on' THEN
    CREATE TEMP TABLE items (id integer) AS SELECT 1;
  END IF;
END $$;
COMMENT ON TABLE items IS 'current inventory';
COMMENT ON COLUMN items.id IS 'identifier';
