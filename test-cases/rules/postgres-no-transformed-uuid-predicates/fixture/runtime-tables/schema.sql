CREATE TABLE public.sensor_readings (
    reading_id uuid,
    sensor_number bigint,
    measured_on date NOT NULL
) PARTITION BY RANGE (measured_on);

CREATE FUNCTION public.create_reading_partition(month_start date)
RETURNS void LANGUAGE plpgsql AS $$
BEGIN
    EXECUTE format(
        'CREATE TABLE public.%I PARTITION OF public.sensor_readings FOR VALUES FROM (%L) TO (%L)',
        'sensor_readings_' || to_char(month_start, 'YYYYMM'),
        month_start,
        month_start + interval '1 month'
    );
END
$$;

CREATE TABLE public.sensor_readings_202401 (sensor_number uuid);
