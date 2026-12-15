CREATE TABLE public.control (id integer);

DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    CREATE SEQUENCE public.seq;
  END IF;
END $$;
CREATE MATERIALIZED VIEW public.report AS SELECT 1 AS id;
CREATE UNIQUE INDEX IF NOT EXISTS seq ON public.report (id);
