DO $$
BEGIN
  IF pg_catalog.to_regclass('public.items') IS NOT NULL THEN
    COMMENT ON TABLE public.items IS 'guarded';
  END IF;
END $$;
