CREATE FUNCTION public.late_overload(input integer DEFAULT 0) RETURNS integer
LANGUAGE sql RETURN input;
