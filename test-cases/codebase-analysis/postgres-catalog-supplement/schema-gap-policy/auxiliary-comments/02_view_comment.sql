DO $$
BEGIN
  IF current_setting('migration.add_comments', true) = 'on' THEN
    COMMENT ON VIEW public.order_summary IS 'Updated order summary';
  END IF;
END $$;
