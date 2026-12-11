SELECT sample_size FROM sensor_readings GROUP BY sample_size ORDER BY COUNT(is_calibrated);
SELECT sample_size FROM sensor_readings GROUP BY sample_size ORDER BY COUNT(sample_size);
SELECT * FROM (
  SELECT sample_size FROM sensor_readings GROUP BY sample_size ORDER BY COUNT(is_calibrated)
) AS sorted;
