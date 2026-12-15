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
