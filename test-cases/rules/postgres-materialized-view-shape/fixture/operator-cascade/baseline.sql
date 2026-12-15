CREATE FUNCTION public.same_int(integer, integer) RETURNS boolean
LANGUAGE sql IMMUTABLE AS $$ SELECT $1 = $2 $$;
CREATE OPERATOR public.+ (FUNCTION = public.same_int, LEFTARG = integer, RIGHTARG = integer);
CREATE TYPE public.token AS ENUM ('ok');
CREATE FUNCTION public.compare_token(public.token, integer) RETURNS boolean
LANGUAGE sql IMMUTABLE AS $$ SELECT $2 = 1 $$;
CREATE OPERATOR public.+ (FUNCTION = public.compare_token, LEFTARG = public.token, RIGHTARG = integer);
