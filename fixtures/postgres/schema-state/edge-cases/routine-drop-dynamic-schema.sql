DROP ROUTINE IF EXISTS public.old_value() CASCADE;
CREATE SCHEMA relocated;
DO $$
BEGIN
  EXECUTE current_setting('app.schema_ddl');
END
$$;
