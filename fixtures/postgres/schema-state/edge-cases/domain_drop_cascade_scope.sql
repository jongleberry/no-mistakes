CREATE DOMAIN public.order_number AS integer;
CREATE DOMAIN public.quantity AS integer;
CREATE DOMAIN public.limited_quantity AS public.quantity;
CREATE TABLE public.orders (id public.order_number PRIMARY KEY, amount public.limited_quantity);
CREATE FUNCTION public.read_quantity(public.limited_quantity) RETURNS integer
    LANGUAGE sql RETURN 1;
CREATE FUNCTION public.read_order(public.order_number) RETURNS integer
    LANGUAGE sql RETURN 2;
DROP DOMAIN public.quantity CASCADE;
CREATE TABLE public.new_orders (id public.order_number PRIMARY KEY);
