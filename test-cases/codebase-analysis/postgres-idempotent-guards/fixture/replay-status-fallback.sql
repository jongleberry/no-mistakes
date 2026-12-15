CREATE TYPE app.status AS ENUM ('ready');
CREATE TYPE public.status AS ENUM ('ready');
CREATE FUNCTION public.answer(app.status) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
DO $$ BEGIN
  IF current_setting('migration.drop_type', true) = 'on' THEN
    EXECUTE 'DROP TYPE app.status CASCADE';
  ELSE
    EXECUTE 'DROP FUNCTION public.answer(app.status)';
  END IF;
END $$;
SET search_path TO app, public;
CREATE FUNCTION public.answer(status DEFAULT 'ready') RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
CREATE VIEW public.responses AS SELECT public.answer() AS value;
DROP TYPE IF EXISTS app.status CASCADE;
