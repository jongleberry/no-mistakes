SET search_path TO public, archive;
CREATE TABLE public.sample_rows (is_calibrated integer);
CREATE TABLE archive.sample_rows (is_calibrated integer);
CREATE VIEW public.sample_feed AS SELECT is_calibrated FROM sample_rows;
CREATE TEMP VIEW sensor_readings AS SELECT is_calibrated FROM public.sample_feed;
DROP TABLE archive.sample_rows CASCADE;
SELECT COUNT(is_calibrated) FROM sensor_readings;
SELECT COUNT(is_calibrated) FROM public.sensor_readings;
