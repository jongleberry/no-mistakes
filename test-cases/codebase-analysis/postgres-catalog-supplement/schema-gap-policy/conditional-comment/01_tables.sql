CREATE TABLE items (id bigint);
COMMENT ON TABLE items IS 'inventory';
DO $$
BEGIN
  IF false THEN
    COMMENT ON TABLE items IS NULL;
  END IF;
END $$;
