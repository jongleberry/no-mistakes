CREATE TABLE public.accounts(id integer PRIMARY KEY, parent integer);
CREATE TABLE other.accounts(id integer, parent integer);
CREATE TABLE public.pg_namespace(id integer PRIMARY KEY);
CREATE TABLE public.codes(code varchar PRIMARY KEY);
CREATE OPERATOR public.= (LEFTARG=varchar, RIGHTARG=varchar, FUNCTION=public.eq_ci);
