CREATE TABLE public.control (id integer);
CREATE TYPE public.mood AS ENUM ('a');
DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    DROP TYPE public.mood RESTRICT;
  END IF;
END $$;
CREATE DOMAIN public.customer_id AS integer;
DO $$ BEGIN
  IF to_regtype('public.customer_id') IS NULL THEN
    CREATE DOMAIN public.customer_id AS integer;
  END IF;
END $$;
CREATE TABLE public.customers (id public.customer_id PRIMARY KEY);
CREATE SCHEMA app;
CREATE TYPE app.status AS ENUM ('a');
CREATE TYPE public.status AS ENUM ('b');
DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    DROP TYPE app.status RESTRICT;
  END IF;
END $$;
SET search_path TO app, public;
CREATE TABLE public.orders (id status PRIMARY KEY);
CREATE DOMAIN public.end_time AS timestamptz;
DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    DROP TYPE public.end_time;
    CREATE DOMAIN public.end_time AS text;
  END IF;
END $$;
CREATE TABLE public.events (status text, started_at timestamptz, completed_at public.end_time);
CREATE TYPE app.finish AS ENUM ('a');
CREATE DOMAIN public.finish AS timestamptz;
DO $$ BEGIN
  IF current_setting('app.label', true) = 'on' THEN
    EXECUTE 'ALTER TYPE app.finish ADD VALUE ''b''';
  END IF;
END $$;
DO $$ BEGIN
  IF current_setting('app.drop', true) = 'on' THEN
    DROP TYPE finish RESTRICT;
  END IF;
END $$;
CREATE TABLE public.tasks (status text, started_at timestamptz, completed_at public.finish);
