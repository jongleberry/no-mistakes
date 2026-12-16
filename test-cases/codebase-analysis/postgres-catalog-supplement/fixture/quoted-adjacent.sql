SET search_path = pg_catalog, "O""""ps";
CREATE OPERATOR /* schema */ "O""""ps".= (LEFTARG=varchar, RIGHTARG=varchar, FUNCTION=public.eq_ci);
CREATE TABLE public.orders (phase varchar, CONSTRAINT paid CHECK (phase = 'paid'));
CREATE INDEX paid_idx ON public.orders (phase) WHERE phase = 'paid';
