CREATE TEMP TABLE sensor_readings (is_calibrated integer);
SET search_path TO archive, public, pg_temp, pg_catalog;
CREATE TABLE archive.sensor_readings (is_calibrated integer);
SELECT COUNT(is_calibrated) FROM sensor_readings;
SELECT COUNT(is_calibrated) FROM public.sensor_readings;
