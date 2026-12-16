SET search_path = pg_catalog, public;
CREATE OPERATOR public.< (LEFTARG=varchar, RIGHTARG=text, FUNCTION=public.lt_mixed);
CREATE TABLE public.sales(tenant_id integer, order_id integer, phase varchar, CONSTRAINT unrelated CHECK(phase = 'paid'));
CREATE OPERATOR public.= (LEFTARG=varchar, RIGHTARG=text, FUNCTION=public.eq_mixed);
ALTER TABLE public.sales ADD CONSTRAINT early CHECK(phase = 'paid');
CREATE INDEX wide ON public.sales(tenant_id, order_id) WHERE phase = 'paid';
CREATE OPERATOR public.= (LEFTARG=varchar, RIGHTARG=varchar, FUNCTION=public.eq_ci);
ALTER TABLE public.sales ADD CONSTRAINT late CHECK(phase = 'paid');
CREATE INDEX narrow ON public.sales(tenant_id) WHERE phase = 'paid';
