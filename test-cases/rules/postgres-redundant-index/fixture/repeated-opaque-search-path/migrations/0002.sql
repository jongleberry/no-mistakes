SELECT set_config('search_path', 'tenant', false);
SET search_path TO DEFAULT;
CREATE FUNCTION public.opaque_path() RETURNS integer LANGUAGE SQL AS 'SELECT 1';
