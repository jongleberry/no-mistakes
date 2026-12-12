SELECT sensor_number FROM public.sensor_readings_202601 WHERE sensor_number::text = $1;
SELECT reading_id FROM public.sensor_readings_202601 WHERE reading_id::text = $1;
SELECT sensor_number FROM public.unlisted_readings_202601 WHERE sensor_number::text = $1;
SELECT sensor_number FROM public.sensor_readings_202401 WHERE sensor_number::text = $1;
