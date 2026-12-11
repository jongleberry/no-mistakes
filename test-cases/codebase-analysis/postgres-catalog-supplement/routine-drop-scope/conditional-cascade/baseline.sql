CREATE FUNCTION public.same_int(integer, integer) RETURNS boolean
LANGUAGE sql IMMUTABLE AS $$ SELECT $1 = $2 $$;
CREATE OPERATOR public.+ (
  FUNCTION = public.same_int, LEFTARG = integer, RIGHTARG = integer
);
