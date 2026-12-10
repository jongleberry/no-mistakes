CREATE TYPE public.text AS ENUM ('active');
SELECT pg_catalog.set_config('search_path', 'public' || ', pg_catalog', false);
CREATE MATERIALIZED VIEW public.unknown_cast AS SELECT 'active'::text AS status;
CREATE MATERIALIZED VIEW public.unknown_fixed_cast AS SELECT 1::integer AS id;
