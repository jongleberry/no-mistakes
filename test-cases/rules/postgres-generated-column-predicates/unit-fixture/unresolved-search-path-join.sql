CREATE SCHEMA audit;
CREATE TABLE public.orders (id uuid PRIMARY KEY, created_at timestamptz);
CREATE TABLE audit.orders (
    id uuid PRIMARY KEY,
    created_at timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED
);
CREATE TABLE public.customers (id uuid PRIMARY KEY);

SET search_path TO '$user', public;

SELECT 1 FROM public.orders JOIN customers ON true WHERE created_at > now();
