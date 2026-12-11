CREATE TEMP VIEW sensor_readings AS SELECT 1 AS is_calibrated;
ALTER VIEW pg_temp.sensor_readings RENAME TO sampled_values;
SELECT COUNT(is_calibrated) FROM sensor_readings;
SELECT COUNT(is_calibrated) FROM sampled_values;
