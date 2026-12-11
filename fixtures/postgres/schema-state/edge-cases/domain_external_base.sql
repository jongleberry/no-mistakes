CREATE DOMAIN public.order_code AS shared.external_code;
CREATE TABLE public.orders (id uuid, code order_code);
