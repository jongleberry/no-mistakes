CREATE TABLE items (id bigint, stable bigint, short_note bigint, restored bigint);
COMMENT ON COLUMN items.short_note IS 'x';
DO $$
BEGIN
  IF false THEN
    COMMENT ON COLUMN items.id IS 'identifier';
    COMMENT ON COLUMN items.short_note IS NULL;
    COMMENT ON COLUMN items.restored IS 'temporary';
  END IF;
END $$;
COMMENT ON COLUMN items.restored IS NULL;
