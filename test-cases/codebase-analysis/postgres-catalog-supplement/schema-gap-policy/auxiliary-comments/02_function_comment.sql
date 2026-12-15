DO $$
BEGIN
  IF current_setting('migration.add_comments', true) = 'on' THEN
    COMMENT ON FUNCTION public.normalize_code(text) IS 'Normalizes order lookup codes';
  END IF;
END $$;
