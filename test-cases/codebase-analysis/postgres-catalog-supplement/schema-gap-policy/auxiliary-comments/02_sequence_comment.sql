DO $$
BEGIN
  IF current_setting('migration.add_comments', true) = 'on' THEN
    COMMENT ON SEQUENCE public.invoice_number_seq IS 'Invoice sequence counter';
  END IF;
END $$;
