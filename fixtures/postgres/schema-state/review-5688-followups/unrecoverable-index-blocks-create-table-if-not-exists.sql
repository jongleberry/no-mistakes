CREATE TABLE public.docs (body text);
SELECT set_config('search_path', 'public' || '', false);
CREATE TABLE ix (x int);
SET search_path TO public;
DROP TABLE IF EXISTS public.ix;
CREATE INDEX ix ON public.docs USING gist (body gist_trgm_ops(siglen = 32));
CREATE TABLE IF NOT EXISTS public.ix (id int);
