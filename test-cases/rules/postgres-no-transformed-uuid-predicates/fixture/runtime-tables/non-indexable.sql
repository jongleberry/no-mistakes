SELECT reading_id FROM public.sensor_readings_202601 GROUP BY reading_id HAVING reading_id::text > $1;
SELECT reading_id FROM public.sensor_readings_202601 WHERE reading_id::text = $1;
SELECT reading_id FROM public.sensor_readings_202601
WHERE sensor_number = $1 AND num_nonnulls(reading_id) > sensor_number;
SELECT reading_id FROM public.sensor_readings_202601
WHERE num_nonnulls(reading_id) > sensor_number;

SELECT 1
FROM public.sensor_readings_202601 AS a
LEFT JOIN public.sensor_readings_202602 AS b
    ON b.reading_id = COALESCE(a.reading_id, md5(b.sensor_number::text)::uuid);
