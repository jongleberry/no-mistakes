DO $$
BEGIN
  IF current_setting('migration.add_comments', true) = 'on' THEN
    COMMENT ON VIEW public.external_summary IS 'External order summary';
  END IF;
END $$;
