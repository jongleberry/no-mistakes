CREATE SCHEMA staging;
CREATE TABLE public.accounts (id serial, code text);
CREATE INDEX ON public.accounts (code);
CREATE TABLE public.orders (id integer, code text);
CREATE UNIQUE INDEX orders_code_idx ON public.orders (code);
