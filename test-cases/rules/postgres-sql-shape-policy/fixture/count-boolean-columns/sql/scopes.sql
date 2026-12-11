SELECT pg_catalog.count(("Readings".is_calibrated)) FROM public.sensor_readings AS "Readings";
SELECT count(DISTINCT is_calibrated), count(*) FROM sensor_readings;
SELECT count(is_calibrated) FROM unmapped_readings;
SELECT count(is_calibrated) FROM sensor_readings AS r(first_sample, is_calibrated);
SELECT count(is_calibrated) FROM sensor_readings CROSS JOIN unmapped_readings;
WITH sensor_readings AS (SELECT 1 AS is_calibrated)
SELECT count(is_calibrated) FROM sensor_readings;
WITH sensor_readings AS (SELECT count(is_calibrated) FROM sensor_readings)
SELECT * FROM sensor_readings;
SELECT (SELECT count(is_calibrated) FROM unmapped_readings) FROM sensor_readings;
SELECT (SELECT count(1)) FROM sensor_readings;
SELECT count(is_calibrated::boolean) FROM sensor_readings;
-- no-mistakes-disable-next-line postgres-sql-shape-policy
SELECT count(is_calibrated) FROM sensor_readings;
