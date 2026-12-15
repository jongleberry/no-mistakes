CREATE TABLE public.control (id integer);
CREATE FUNCTION public.f() RETURNS int LANGUAGE sql AS 'SELECT 1';
DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    DROP FUNCTION public.f() RESTRICT;
  END IF;
END $$;
