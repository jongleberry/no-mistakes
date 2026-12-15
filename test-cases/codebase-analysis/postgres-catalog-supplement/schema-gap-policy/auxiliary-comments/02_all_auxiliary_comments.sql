DO $$
BEGIN
  IF current_setting('migration.add_comments', true) = 'on' THEN
    COMMENT ON VIEW public.order_summary IS 'Updated order summary';
    COMMENT ON MATERIALIZED VIEW public.order_totals IS 'Updated order totals';
    COMMENT ON TYPE public.order_status IS 'Order payment status';
    COMMENT ON FUNCTION public.normalize_code(text) IS 'Normalizes order lookup codes';
    COMMENT ON SEQUENCE public.invoice_number_seq IS 'Invoice sequence counter';
  END IF;
END $$;
