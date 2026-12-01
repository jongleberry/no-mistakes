WITH settings AS (
  WITH defaults AS (SELECT 42 AS ceiling)
  SELECT defaults.ceiling FROM defaults
)
SELECT settings.ceiling FROM settings;

WITH settings AS (SELECT 42 AS ceiling, 73 AS ceiling)
SELECT 1 FROM settings;

WITH settings AS (SELECT 42 AS ceiling)
SELECT settings.ceiling FROM settings;
