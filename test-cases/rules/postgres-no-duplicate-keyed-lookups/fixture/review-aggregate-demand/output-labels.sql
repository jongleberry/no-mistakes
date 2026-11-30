SELECT ((SELECT 1 AS inner_name)),
       (SELECT i.* FROM (VALUES (1)) AS i(v)),
       CAST('1' AS bit),
       CASE WHEN true THEN 1 ELSE NULL END,
       CASE WHEN true THEN CAST('1' AS bit) ELSE CAST('0' AS bit) END;
