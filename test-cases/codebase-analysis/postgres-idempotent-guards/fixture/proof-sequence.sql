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
CREATE TABLE public.first_owner (id integer);
CREATE TABLE public.second_owner (id integer);
CREATE MATERIALIZED VIEW public.lookup AS SELECT 1 AS id;
CREATE TABLE public.staging (id integer);
CREATE TABLE public.competing (id integer);
CREATE SEQUENCE public.owned_seq OWNED BY public.first_owner.id;
CREATE SEQUENCE public.shared_name;
DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    CREATE SEQUENCE app.owned_seq;
    CREATE SEQUENCE app.shared_name;
  END IF;
END $$;
DROP SEQUENCE IF EXISTS owned_seq;
DROP SEQUENCE IF EXISTS shared_name;
CREATE SEQUENCE IF NOT EXISTS public.owned_seq OWNED BY public.second_owner.id;
CREATE INDEX IF NOT EXISTS shared_name ON public.staging (id);
CREATE SEQUENCE IF NOT EXISTS public.shared_name;
DROP TABLE public.staging;
DROP TABLE public.first_owner;
DROP TABLE public.second_owner;
CREATE UNIQUE INDEX IF NOT EXISTS owned_seq ON public.lookup (id);
CREATE UNIQUE INDEX IF NOT EXISTS shared_name ON public.competing (id);
