CREATE TABLE public.items (id integer);
CREATE INDEX projected_idx ON public.items (id);
CREATE INDEX catalog_qualified_idx ON postgres.public.items (id);
ALTER TABLE postgres.public.items DROP COLUMN id;
CREATE FUNCTION public.qualified_arg(postgres.public.items[]) RETURNS integer LANGUAGE SQL AS 'SELECT 1';
CREATE FUNCTION public.line_arg(line, pg_catalog._line) RETURNS integer LANGUAGE SQL AS 'SELECT 2';
DROP FUNCTION public.line_arg(pg_catalog.line, line[]);
DO $$
BEGIN
    CREATE EXTENSION pg_trgm VERSION '1.6';
END
$$;
