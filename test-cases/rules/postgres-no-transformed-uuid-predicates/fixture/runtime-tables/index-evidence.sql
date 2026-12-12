SELECT 1
FROM public.sensor_readings_202601 AS r
JOIN public.unlisted_readings_202601 AS u ON u.entry_code = r.sensor_number
WHERE lower(r.reading_id::text || sensor_number::text) = $1;

SELECT 1
FROM public.sensor_readings_202601 AS a
LEFT JOIN public.sensor_readings_202602 AS b
    ON b.reading_id = COALESCE(a.reading_id, $1::uuid);

SELECT EXISTS (
  SELECT 1
  FROM public.sensor_readings_202601 AS a
  LEFT JOIN public.sensor_readings_202602 AS b
    ON b.reading_id = COALESCE(a.reading_id, md5(b.sensor_number::text)::uuid)
   AND b.reading_id = parent.reading_id
)
FROM public.sensor_readings AS parent;
