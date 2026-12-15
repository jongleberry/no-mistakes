DO $$
BEGIN
  IF current_setting('migration.add_comments', true) = 'on' THEN
    COMMENT ON TYPE public.order_status IS 'Order payment status';
  END IF;
END $$;
