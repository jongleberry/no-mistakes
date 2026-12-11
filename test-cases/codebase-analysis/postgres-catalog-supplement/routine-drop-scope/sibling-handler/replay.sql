DROP ROUTINE IF EXISTS public.legacy() CASCADE;
DO $$
BEGIN
  BEGIN
    NULL;
  EXCEPTION WHEN division_by_zero THEN
    NULL;
  END;
  CREATE SCHEMA app;
END
$$;
