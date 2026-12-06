CREATE TABLE items (id integer PRIMARY KEY);

DO $$
BEGIN
  IF current_user = 'migration_role' THEN
    ALTER TABLE items DROP CONSTRAINT items_pkey;
  END IF;
END $$;
