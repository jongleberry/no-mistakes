DO $$
BEGIN
  IF pg_catalog.to_regclass('tenant.items') IS NOT NULL THEN
    COMMENT ON COLUMN tenant.items.id IS 'guarded';
  END IF;
END $$;
