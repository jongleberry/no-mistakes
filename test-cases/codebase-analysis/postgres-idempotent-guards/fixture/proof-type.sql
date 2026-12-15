CREATE TABLE public.control (id integer);
CREATE TYPE public.mood AS ENUM ('a');
DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    DROP TYPE public.mood RESTRICT;
  END IF;
END $$;
