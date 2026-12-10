DROP ROUTINE IF EXISTS public.old_value() CASCADE;
CREATE SCHEMA relocated;
EXECUTE schema_maintenance;
