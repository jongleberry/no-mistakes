SET search_path TO public;
CREATE TABLE public.control (id integer);
DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    EXECUTE 'CREATE TEMP TABLE control (id integer)';
  END IF;
END $$;
DO $$ BEGIN
  EXECUTE 'DROP TABLE IF EXISTS pg_temp.control';
  RAISE EXCEPTION 'rollback';
EXCEPTION WHEN OTHERS THEN NULL;
END $$;
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conrelid = 'public.control'::regclass AND conname = 'control_pk') THEN
    ALTER TABLE control ADD CONSTRAINT control_pk PRIMARY KEY (id);
  END IF;
END $$;
