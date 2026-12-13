SET search_path TO tenant;
DO $$
BEGIN
  IF current_setting('app.flag', true) = 'on' THEN
    EXECUTE 'CREATE TEMP TABLE items (id integer)';
  END IF;
END $$;
COMMENT ON TABLE items IS 'stock';
COMMENT ON COLUMN items.id IS 'identifier';
