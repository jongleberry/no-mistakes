CREATE TABLE public.control (id integer);
CREATE TABLE public.items (id integer);
CREATE VIEW public.v AS SELECT id FROM public.items;
DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    DROP TABLE public.items CASCADE;
  END IF;
END $$;
