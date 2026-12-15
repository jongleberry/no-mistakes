CREATE TYPE app.status AS ENUM ('ready');
CREATE TYPE public.status AS ENUM ('ready');
CREATE TYPE app.category AS ENUM ('item');
CREATE TYPE public.category AS ENUM ('item');
CREATE FUNCTION public.answer(app.status, app.category) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
CREATE FUNCTION public.answer(public.status, app.category) RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
CREATE FUNCTION public.answer(public.status, public.category) RETURNS integer LANGUAGE sql AS $$ SELECT 3 $$;
DO $$ BEGIN
  IF current_setting('migration.drop_type', true) = 'on' THEN
    EXECUTE 'DROP TYPE app.status CASCADE';
  END IF;
END $$;
SET search_path TO app, public;
DO $$ BEGIN
  IF current_setting('migration.replace', true) = 'on' THEN
    EXECUTE 'CREATE OR REPLACE FUNCTION public.answer(status, category) RETURNS integer LANGUAGE sql AS $body$ SELECT 4 $body$';
  END IF;
END $$;
