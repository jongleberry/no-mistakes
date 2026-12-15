CREATE SCHEMA staging;
CREATE SEQUENCE staging.expr_seq;
CREATE TABLE staging.items (id integer, active boolean);
CREATE INDEX items_expr_idx ON staging.items (abs(id)) WHERE active;
CREATE TABLE public.items (id integer);
CREATE UNIQUE INDEX items_uidx ON public.items (id);
CREATE TABLE public.orders (item_id integer REFERENCES public.items (id));

DROP SEQUENCE staging.expr_seq CASCADE;
SET search_path = staging, public;
DROP INDEX IF EXISTS items_uidx CASCADE;
