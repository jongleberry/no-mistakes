SET search_path = pg_catalog, public;
CREATE TABLE public.sales(tenant_id integer, document_sha256 text, phase varchar);
CREATE UNIQUE INDEX one_paid ON public.sales(tenant_id) WHERE phase IN ('paid');
CREATE UNIQUE INDEX one_digest ON public.sales(lower(document_sha256)) WHERE phase IN ('paid');
CREATE OPERATOR public.= (LEFTARG=varchar, RIGHTARG=varchar, FUNCTION=public.eq_ci);
