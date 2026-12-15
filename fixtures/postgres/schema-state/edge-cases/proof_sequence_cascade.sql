CREATE SCHEMA app;
SET search_path TO app, public;
CREATE TABLE public.first_owner (id integer);
CREATE TABLE public.second_owner (id integer);
CREATE TABLE public.staging (id integer);
CREATE TABLE public.keep (id integer PRIMARY KEY);
CREATE TABLE public.parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE public.leaf PARTITION OF public.parent DEFAULT;
CREATE TABLE app.untracked (id integer);
CREATE SEQUENCE public.replacement OWNED BY public.first_owner.id;
CREATE SEQUENCE public.parent_key OWNED BY public.first_owner.id;
CREATE SEQUENCE public.keep_key OWNED BY public.first_owner.id;
DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    CREATE SEQUENCE app.replacement;
    CREATE SEQUENCE app.parent_key;
    CREATE SEQUENCE app.keep_key;
  END IF;
END $$;
DROP SEQUENCE IF EXISTS replacement;
DROP SEQUENCE IF EXISTS parent_key;
DROP SEQUENCE IF EXISTS keep_key;
CREATE INDEX IF NOT EXISTS replacement ON public.staging (id);
CREATE SEQUENCE IF NOT EXISTS public.replacement OWNED BY public.second_owner.id;
CREATE UNIQUE INDEX IF NOT EXISTS parent_key ON public.parent (id);
CREATE UNIQUE INDEX IF NOT EXISTS keep_key ON public.keep (id);
DROP TABLE public.first_owner;
DROP TABLE public.staging;
CREATE TABLE IF NOT EXISTS public.replacement (tags text[]);
CREATE UNIQUE INDEX leaf_backup ON public.leaf (id);
CREATE TABLE public.uses_leaf (id integer REFERENCES public.leaf(id));
CREATE TABLE public.uses_primary (id integer REFERENCES public.keep);
DO $$ BEGIN
  IF current_setting('app.create', true) = 'on' THEN
    EXECUTE 'CREATE UNIQUE INDEX parent_key ON app.untracked (id)';
  END IF;
END $$;
CREATE UNIQUE INDEX other_key ON app.untracked (id);
CREATE TABLE public.uses_untracked (id integer REFERENCES app.untracked(id));
CREATE SCHEMA archive;
CREATE MATERIALIZED VIEW public.summary AS SELECT 1 AS id;
CREATE INDEX jobs_pkey ON public.summary (id);
CREATE INDEX tasks_pkey ON public.summary (id);
DO $$
BEGIN
    IF current_setting('app.move_summary', true) = 'on' THEN
        EXECUTE 'ALTER MATERIALIZED VIEW public.summary SET SCHEMA archive';
    END IF;
END;
$$;

CREATE TABLE archive.tasks (id integer PRIMARY KEY, item integer REFERENCES public.leaf(id)) PARTITION BY RANGE (id);
ALTER TABLE archive.tasks RENAME CONSTRAINT tasks_pkey TO renamed;
CREATE TABLE archive.tasks_child PARTITION OF archive.tasks DEFAULT;
SET search_path TO public, app;
DROP INDEX IF EXISTS keep_key CASCADE;
DROP INDEX IF EXISTS parent_key CASCADE;
