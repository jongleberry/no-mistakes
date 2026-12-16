SET search_path = pg_catalog, public;
CREATE TABLE public.sales(tenant_id integer, order_id integer, phase varchar);
CREATE INDEX wide ON public.sales(tenant_id, order_id) WHERE phase = 'paid';
CREATE OPERATOR public.= (LEFTARG=varchar, RIGHTARG=varchar, FUNCTION=public.eq_ci);
CREATE TABLE public.cloned (LIKE public.sales INCLUDING INDEXES);
CREATE TABLE public.saved (LIKE public.sales INCLUDING INDEXES);
CREATE INDEX narrow ON public.sales(tenant_id) WHERE phase = 'paid';
