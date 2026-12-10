CREATE TABLE t (id bigint, tags text, LIKE missing_source INCLUDING ALL);
DO $$
BEGIN
  IF current_setting('app.migrate_tags', true) = 'on' THEN
    EXECUTE 'ALTER TABLE t ALTER COLUMN tags TYPE text[] USING ARRAY[tags]';
  END IF;
END $$;
