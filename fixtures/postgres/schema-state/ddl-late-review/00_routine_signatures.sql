CREATE FUNCTION public.timed(value interval second(3)) RETURNS integer LANGUAGE sql AS 'SELECT 1';
CREATE FUNCTION public.tagged(value bit varying(5)) RETURNS integer LANGUAGE sql AS 'SELECT 2';
