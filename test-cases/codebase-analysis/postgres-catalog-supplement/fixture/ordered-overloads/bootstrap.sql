CREATE FUNCTION public.lt_mixed(varchar, text) RETURNS boolean LANGUAGE sql IMMUTABLE
AS 'SELECT lower($1::text) < lower($2)';
CREATE FUNCTION public.eq_ci(varchar, varchar) RETURNS boolean LANGUAGE sql IMMUTABLE
AS 'SELECT lower($1::text) = lower($2::text)';
CREATE FUNCTION public.eq_mixed(varchar, text) RETURNS boolean LANGUAGE sql IMMUTABLE
AS 'SELECT lower($1::text) = lower($2)';
