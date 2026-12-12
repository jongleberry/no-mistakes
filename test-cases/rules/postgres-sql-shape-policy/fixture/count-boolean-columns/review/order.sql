SELECT sample_size FROM sensor_readings GROUP BY sample_size ORDER BY COUNT(is_calibrated);
SELECT sample_size FROM sensor_readings GROUP BY sample_size ORDER BY COUNT(sample_size);
SELECT * FROM (
  SELECT sample_size FROM sensor_readings GROUP BY sample_size ORDER BY COUNT(is_calibrated)
) AS sorted;
(SELECT sample_size FROM sensor_readings GROUP BY sample_size) ORDER BY COUNT(is_calibrated);
(WITH sensor_readings AS (SELECT 1 AS sample_size, 1 AS is_calibrated)
 SELECT sample_size FROM sensor_readings GROUP BY sample_size) ORDER BY COUNT(is_calibrated);
