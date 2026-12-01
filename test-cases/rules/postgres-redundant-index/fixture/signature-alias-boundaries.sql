CREATE TYPE public."_any" AS ENUM ('member');
CREATE FUNCTION public.catalog_boundaries(integer, float(24), character(2),
    timestamp(2) with time zone, bit(3), integer[][], "_any")
RETURNS integer LANGUAGE SQL AS 'SELECT 1';
DROP FUNCTION public.catalog_boundaries(pg_catalog.int4, pg_catalog.float4,
    pg_catalog.bpchar, pg_catalog.timestamptz, pg_catalog.bit, pg_catalog._int4,
    public."_any");
