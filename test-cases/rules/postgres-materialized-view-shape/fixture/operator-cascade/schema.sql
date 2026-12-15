CREATE MATERIALIZED VIEW public.control AS SELECT 1 AS id;
CREATE UNIQUE INDEX control_id ON public.control (id);
CREATE INDEX control_partial ON public.control (id) WHERE id > 0;
DROP FUNCTION IF EXISTS public.absent() CASCADE;
DROP ROUTINE IF EXISTS public.retired() RESTRICT;
CREATE MATERIALIZED VIEW public.summary AS SELECT 1 AS id;
CREATE UNIQUE INDEX summary_id ON public.summary (id);
CREATE INDEX summary_partial ON public.summary (id) WHERE id OPERATOR(public.+) 1;
DROP FUNCTION IF EXISTS public.same_int(integer, integer) CASCADE;
