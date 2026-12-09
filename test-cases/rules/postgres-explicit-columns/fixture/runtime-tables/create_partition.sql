CREATE FUNCTION public.create_event_partition(month_start date)
RETURNS void LANGUAGE plpgsql AS $$
BEGIN
    EXECUTE format(
        'CREATE TABLE public.%I PARTITION OF public.events FOR VALUES FROM (%L) TO (%L)',
        'events_' || to_char(month_start, 'YYYYMM'),
        month_start,
        month_start + interval '1 month'
    );
END
$$;
