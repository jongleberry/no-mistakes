CREATE TABLE public.control (id integer);
CREATE VIEW public.inner_v AS SELECT 1 AS id;
CREATE VIEW public.outer_v AS SELECT id FROM public.inner_v;
DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    CREATE OR REPLACE VIEW public.inner_v AS SELECT 2 AS id;
  END IF;
END $$;
