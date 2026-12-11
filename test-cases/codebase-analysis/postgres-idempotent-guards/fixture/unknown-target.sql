CREATE TABLE readers (id integer PRIMARY KEY);
DO $$ BEGIN
  EXECUTE current_setting('migration.schema_change');
END $$;
