CREATE TYPE public.status AS ENUM ('ready');
CREATE FUNCTION public.answer(public.status) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
SET search_path TO "$user", public;
DROP FUNCTION answer(public.status);
SET search_path TO public;
CREATE FUNCTION public.answer(status) RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
CREATE VIEW public.responses AS SELECT public.answer('ready'::public.status) AS value;
