CREATE FUNCTION public.retired(integer, integer) RETURNS integer
LANGUAGE sql IMMUTABLE AS $$ SELECT $1 OPERATOR(pg_catalog.+) $2 $$;
CREATE OPERATOR public.+ (FUNCTION = public.retired, LEFTARG = integer, RIGHTARG = integer);
