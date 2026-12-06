CREATE TABLE public.orders (
    id uuid PRIMARY KEY,
    created_at timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED,
    status text NOT NULL
);

SELECT id FROM public.orders WHERE created_at > now();

SET search_path TO '$user', public;

SELECT id FROM orders WHERE created_at > now();
SELECT id FROM orders WHERE status = 'open';
SELECT id FROM public.orders WHERE created_at > now();
