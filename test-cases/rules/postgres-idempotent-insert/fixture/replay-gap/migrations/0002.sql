DO $$
BEGIN
  EXECUTE format('ALTER TABLE %I ADD COLUMN b int', current_setting('app.table'));
END $$;
