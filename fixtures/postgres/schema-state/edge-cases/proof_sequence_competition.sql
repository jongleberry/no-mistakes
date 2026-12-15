CREATE SCHEMA app;
SET search_path TO app, public;
CREATE SEQUENCE public.view_name;
DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    CREATE SEQUENCE app.view_name;
  END IF;
END $$;
DROP SEQUENCE IF EXISTS view_name;
CREATE MATERIALIZED VIEW public.handoff AS SELECT 1 AS id;
CREATE INDEX IF NOT EXISTS view_name ON public.handoff (id);
ALTER MATERIALIZED VIEW public.handoff SET SCHEMA app;
CREATE SEQUENCE IF NOT EXISTS app.view_name;
DROP MATERIALIZED VIEW app.handoff;
CREATE TABLE IF NOT EXISTS app.view_name (tags text[]);
CREATE TABLE public.first_owner (id integer);
CREATE TABLE public.second_owner (id integer);
CREATE TABLE public.lookup (id integer);
CREATE SEQUENCE public.owned_seq OWNED BY public.first_owner.id;
CREATE SEQUENCE public.single_seq OWNED BY public.first_owner.id;
DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    CREATE SEQUENCE app.owned_seq;
    CREATE SEQUENCE app.single_seq;
  END IF;
END $$;
DROP SEQUENCE IF EXISTS owned_seq;
DROP SEQUENCE IF EXISTS single_seq;
CREATE SEQUENCE IF NOT EXISTS public.owned_seq OWNED BY public.second_owner.id;
CREATE SEQUENCE IF NOT EXISTS public.single_seq OWNED BY public.second_owner.id;
DROP TABLE public.first_owner;
CREATE TABLE public.staging (id integer);
CREATE INDEX IF NOT EXISTS owned_seq ON public.staging (id);
CREATE INDEX IF NOT EXISTS single_seq ON public.staging (id);
DROP TABLE public.second_owner;
CREATE UNIQUE INDEX IF NOT EXISTS owned_seq ON public.lookup (id);
CREATE UNIQUE INDEX other_unique ON public.lookup (id);
CREATE TABLE public.single_parent (id integer);
CREATE UNIQUE INDEX IF NOT EXISTS single_seq ON public.single_parent (id);
CREATE UNIQUE INDEX other_single ON public.single_parent (id);
CREATE TABLE public.single_child (row_id integer PRIMARY KEY, lookup_id integer REFERENCES public.single_parent(id));
CREATE TABLE public.child (row_id integer PRIMARY KEY, lookup_id integer REFERENCES public.lookup(id));
CREATE TABLE public.control (id integer PRIMARY KEY);
CREATE TABLE public.other_child (parent_id integer REFERENCES public.control(id));
CREATE TABLE app.unrelated (id integer);
CREATE INDEX owned_seq ON app.unrelated (id);
CREATE TABLE app.accounts (id integer PRIMARY KEY);
DO $$ BEGIN
  IF current_setting('app.extra', true) = 'on' THEN
    EXECUTE 'CREATE INDEX extra ON app.accounts (id)';
  END IF;
END $$;
CREATE TABLE public.account_links (account_id integer REFERENCES app.accounts(id));
SET search_path TO public, app;
DROP INDEX IF EXISTS owned_seq CASCADE;
DROP INDEX IF EXISTS public.single_seq CASCADE;
