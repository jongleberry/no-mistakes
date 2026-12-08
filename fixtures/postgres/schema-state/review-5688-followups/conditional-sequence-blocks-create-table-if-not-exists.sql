SELECT set_config('search_path', 'public' || '', false);
CREATE TABLE seq (old_id integer);
SET search_path TO public;
DROP TABLE IF EXISTS public.seq;

DO $$ BEGIN
  IF current_setting('app.mode', true) = 'legacy' THEN
    NULL;
    CREATE SEQUENCE public.seq;
  END IF;
END $$;

CREATE TABLE IF NOT EXISTS public.seq (id integer);
