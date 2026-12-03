CREATE FUNCTION public.runtime_target() RETURNS integer LANGUAGE sql AS 'SELECT 1';
CREATE VIEW public.external_routine_consumer AS SELECT historical.runtime_target() AS value;
CREATE VIEW public.unrelated_routine_control AS SELECT 3 AS value;
SELECT set_config('search_path', 'historical' || ', public', false);
DROP FUNCTION runtime_target() CASCADE;
