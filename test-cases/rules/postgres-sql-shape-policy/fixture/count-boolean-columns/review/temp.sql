CREATE TEMP TABLE sensor_readings (is_calibrated integer);
SELECT COUNT(is_calibrated) FROM sensor_readings;
SELECT COUNT(is_calibrated) FROM public.sensor_readings;
ALTER TABLE sensor_readings RENAME TO sampled_values;
CREATE VIEW sensor_readings AS SELECT is_calibrated FROM sampled_values;
SELECT COUNT(is_calibrated) FROM sensor_readings;
DROP VIEW sensor_readings;
SELECT COUNT(is_calibrated) FROM sensor_readings;
