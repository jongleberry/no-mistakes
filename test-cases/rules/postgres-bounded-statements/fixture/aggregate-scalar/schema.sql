CREATE TABLE public.items (id bigint);
CREATE FUNCTION public.make_pair(bigint) RETURNS public.items LANGUAGE SQL AS 'SELECT $1';
CREATE FUNCTION public.many(bigint) RETURNS SETOF bigint LANGUAGE SQL AS 'SELECT $1';
CREATE FUNCTION public.generate_series(text, text) RETURNS text LANGUAGE SQL AS 'SELECT $1';
