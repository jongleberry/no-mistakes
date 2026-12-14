DO $$
BEGIN
  IF pg_catalog.to_regclass('public.items') IS NOT NULL THEN
    COMMENT ON COLUMN public.items.id IS 'guarded';
  END IF;
END $$;
