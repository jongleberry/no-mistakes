WITH bounds AS MATERIALIZED (
  SELECT uuidv7(clock_timestamp() - interval '1 day') AS lower_id
), nested AS (
  SELECT (SELECT clock_timestamp()) AS measured_at
)
SELECT bounds.lower_id, clock_timestamp() FROM bounds, nested;

SELECT random() AS sample FROM events WHERE random() > 0.5;
SELECT clock_timestamp();
