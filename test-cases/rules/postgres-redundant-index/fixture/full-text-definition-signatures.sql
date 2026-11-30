CREATE FUNCTION public.find_matches(tsvector, tsquery[]) RETURNS boolean LANGUAGE SQL AS 'SELECT false';
CREATE OR REPLACE FUNCTION public.find_matches(pg_catalog.tsvector, pg_catalog._tsquery) RETURNS boolean LANGUAGE SQL AS 'SELECT true';
DROP FUNCTION public.find_matches(tsvector, tsquery[]);
