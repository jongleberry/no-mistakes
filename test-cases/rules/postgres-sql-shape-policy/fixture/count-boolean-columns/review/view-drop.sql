CREATE TABLE public.sample_rows (is_calibrated integer);
CREATE VIEW public.sample_feed AS SELECT is_calibrated FROM public.sample_rows;
CREATE TEMP VIEW sensor_readings AS SELECT is_calibrated FROM public.sample_feed;
SELECT COUNT(is_calibrated) FROM sensor_readings;
DROP TABLE public.sample_rows CASCADE;
SELECT COUNT(is_calibrated) FROM sensor_readings;
