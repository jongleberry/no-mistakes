CREATE TABLE public.base_table (x int);
SELECT set_config('search_path', 'public' || '', false);
CREATE TABLE ix (x int);
SET search_path TO public;
DROP TABLE IF EXISTS public.ix;

DO $$ BEGIN
  IF current_setting('app.mode', true) = 'legacy' THEN
    CREATE INDEX ix ON public.base_table (x);
  END IF;
END $$;

CREATE TABLE IF NOT EXISTS public.ix (id int);
