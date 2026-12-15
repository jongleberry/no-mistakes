CREATE TABLE public.control (id integer);
CREATE TABLE public.old (id integer);
DROP TABLE public.old CASCADE;
DROP TABLE IF EXISTS public.old CASCADE;
