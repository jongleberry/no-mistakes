CREATE DOMAIN public.quantity AS integer;
CREATE DOMAIN public.limited_quantity AS public.quantity;
CREATE FUNCTION public.read_quantity(public.quantity) RETURNS integer
    LANGUAGE sql RETURN 1;
CREATE FUNCTION public.read_limited_quantity(public.limited_quantity) RETURNS integer
    LANGUAGE sql RETURN 2;
CREATE FUNCTION public.make_quantity() RETURNS public.quantity
    LANGUAGE sql RETURN 1;
CREATE FUNCTION public.call_make_quantity() RETURNS integer
    LANGUAGE sql RETURN public.make_quantity();
CREATE FUNCTION public.keep_quantity(integer) RETURNS integer
    LANGUAGE sql RETURN 3;
CREATE VIEW public.quantity_view AS SELECT 1::public.limited_quantity AS value;
CREATE VIEW public.quantity_copy AS SELECT value FROM public.quantity_view;
CREATE VIEW public.quantity_array AS SELECT NULL::public._quantity AS value;
CREATE VIEW public.unrelated_view AS SELECT 1 AS value;
DO $$
BEGIN
    IF current_setting('app.drop_quantity', true) = 'on' THEN
        EXECUTE 'DROP DOMAIN public.quantity CASCADE';
    END IF;
END;
$$;
