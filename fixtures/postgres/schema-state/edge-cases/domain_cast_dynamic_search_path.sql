CREATE SCHEMA audit;
CREATE DOMAIN public.quantity AS integer;
CREATE DOMAIN audit.quantity AS integer;
SET search_path TO public, audit;
SELECT pg_catalog.set_config('search_path', 'audit' || ',public', false);
CREATE TABLE public.line_items (
    amount integer,
    inferred integer GENERATED ALWAYS AS ((amount::quantity)::integer) STORED,
    qualified integer GENERATED ALWAYS AS ((amount::public.quantity)::integer) STORED
);
ALTER TABLE public.line_items ADD COLUMN added integer
    GENERATED ALWAYS AS ((amount::quantity)::integer) STORED;
DROP TYPE public.quantity CASCADE;
