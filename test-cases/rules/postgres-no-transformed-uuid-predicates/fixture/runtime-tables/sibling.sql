SELECT 1
FROM public.sensor_readings_202601 AS a
LEFT JOIN public.sensor_readings_202602 AS b
  ON b.reading_id = COALESCE(a.reading_id, md5(b.sensor_number::text)::uuid)
 AND b.reading_id = $1::uuid;
