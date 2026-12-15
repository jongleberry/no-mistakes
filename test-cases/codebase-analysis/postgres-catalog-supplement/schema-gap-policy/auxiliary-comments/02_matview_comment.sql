DO $$
BEGIN
  IF current_setting('migration.add_comments', true) = 'on' THEN
    COMMENT ON MATERIALIZED VIEW public.order_totals IS 'Updated order totals';
  END IF;
END $$;
