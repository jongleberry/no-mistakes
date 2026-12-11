CREATE TYPE public.replay_mode AS ENUM ('first');
DO $$
BEGIN
  IF current_setting('app.allow_add', true) = 'on' THEN
    EXECUTE 'ALTER TYPE public.replay_mode ADD VALUE ''second''';
  END IF;
END
$$;
DROP ROUTINE IF EXISTS public.retired() RESTRICT;
CREATE MATERIALIZED VIEW public.summary AS SELECT 1 AS id;
CREATE UNIQUE INDEX summary_id ON public.summary (id);
CREATE INDEX summary_partial ON public.summary (id) WHERE id OPERATOR(public.+) 1;
DROP FUNCTION IF EXISTS public.same_int(integer, integer) CASCADE;
