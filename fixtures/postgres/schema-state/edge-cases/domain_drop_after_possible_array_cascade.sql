CREATE SCHEMA audit;
CREATE DOMAIN public.quantity AS integer;
CREATE DOMAIN audit.quantity AS integer;
SET search_path TO audit, public;
CREATE DOMAIN public.quantity_list AS _quantity;
DROP DOMAIN public.quantity CASCADE;
CREATE TABLE public.orders (id integer, amounts public.quantity_list);
CREATE TABLE public.bare_orders (id integer, amounts quantity_list);
DROP DOMAIN public.quantity_list CASCADE;
