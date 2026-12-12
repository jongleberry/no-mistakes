CREATE TABLE items (id bigint, tags text);
DO $$
BEGIN
  IF false THEN
    ALTER TABLE items ALTER COLUMN tags TYPE text[] USING ARRAY[tags];
  END IF;
END $$;
