CREATE FUNCTION public.prior_path() RETURNS integer LANGUAGE SQL AS 'SELECT 1';
BEGIN;
SET search_path TO DEFAULT;
CALL public.run_migration();
COMMIT AND CHAIN;
