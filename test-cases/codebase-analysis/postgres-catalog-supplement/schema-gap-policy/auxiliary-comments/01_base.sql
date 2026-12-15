CREATE TYPE public.order_status AS ENUM ('pending', 'paid');

CREATE SEQUENCE public.invoice_number_seq;

CREATE FUNCTION public.normalize_code(raw text) RETURNS text
LANGUAGE sql
AS $$
  SELECT lower(raw)
$$;

CREATE TABLE public.orders (
  id integer PRIMARY KEY,
  statuses public.order_status[],
  tags text[]
);

COMMENT ON TABLE public.orders IS 'Customer orders';

CREATE VIEW public.order_summary AS
SELECT id FROM public.orders;

COMMENT ON VIEW public.order_summary IS 'Order summary';

CREATE MATERIALIZED VIEW public.order_totals AS
SELECT id FROM public.orders;

COMMENT ON MATERIALIZED VIEW public.order_totals IS 'Order totals';
