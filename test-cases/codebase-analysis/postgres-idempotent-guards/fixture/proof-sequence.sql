CREATE TABLE public.control (id integer);

DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    CREATE SEQUENCE public.seq;
    CREATE SEQUENCE public.reused;
  END IF;
END $$;
CREATE MATERIALIZED VIEW public.report AS SELECT 1 AS id;
CREATE UNIQUE INDEX IF NOT EXISTS seq ON public.report (id);
DROP SEQUENCE IF EXISTS public.reused;
CREATE TABLE IF NOT EXISTS public.reused (tags text[]);
CREATE SCHEMA app;
SET search_path TO app, public;
CREATE SEQUENCE public.fallback_seq;
DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    CREATE SEQUENCE app.fallback_seq;
  END IF;
END $$;
DROP SEQUENCE IF EXISTS fallback_seq;
CREATE UNIQUE INDEX IF NOT EXISTS fallback_seq ON public.report (id);
CREATE SEQUENCE public.recreated;
DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    CREATE SEQUENCE app.recreated;
  END IF;
END $$;
DROP SEQUENCE IF EXISTS recreated;
CREATE SEQUENCE IF NOT EXISTS public.recreated;
CREATE TABLE public.orders (id integer);
CREATE INDEX IF NOT EXISTS recreated ON public.orders (id);
