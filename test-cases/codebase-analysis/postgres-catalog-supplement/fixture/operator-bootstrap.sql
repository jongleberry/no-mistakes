CREATE FUNCTION public.eq_mixed(varchar, text) RETURNS boolean LANGUAGE sql IMMUTABLE
AS 'SELECT lower($1::text) = lower($2)';
CREATE OPERATOR public.= (LEFTARG=varchar, RIGHTARG=text, FUNCTION=public.eq_mixed);
CREATE FUNCTION public.eq_ci(varchar, varchar) RETURNS boolean LANGUAGE sql IMMUTABLE
AS 'SELECT lower($1::text) = lower($2::text)';
CREATE TABLE public.sales(tenant_id integer, order_id integer, phase varchar,
  CONSTRAINT early CHECK (phase::text = 'paid'::text));
CREATE INDEX wide ON public.sales(tenant_id, order_id) WHERE phase::text = 'paid'::text;
CREATE OPERATOR public.= (LEFTARG=varchar, RIGHTARG=varchar, FUNCTION=public.eq_ci);
