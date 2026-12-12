DO $$
BEGIN
  IF false THEN
    COMMENT ON COLUMN items.stable IS NULL;
    COMMENT ON COLUMN items.id IS NULL;
  END IF;
END $$;
