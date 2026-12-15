SET search_path = pg_catalog, public;
CREATE TABLE public.orders (phase varchar, CONSTRAINT paid CHECK (phase IN ('paid')));
CREATE INDEX paid_idx ON public.orders (phase) WHERE phase = 'paid';
-- public.eq_ci(varchar, varchar) already exists before these migrations.
CREATE OPERATOR public.= (LEFTARG=varchar, RIGHTARG=varchar, FUNCTION=public.eq_ci);
