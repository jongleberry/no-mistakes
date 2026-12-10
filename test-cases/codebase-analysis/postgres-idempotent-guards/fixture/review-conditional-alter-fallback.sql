CREATE TABLE public.readers (id integer PRIMARY KEY);
DO $$ BEGIN
  IF to_regclass('external_relation') IS NOT NULL THEN
    EXECUTE 'ALTER TABLE external_relation RENAME COLUMN old_id TO new_id';
  END IF;
END $$;
