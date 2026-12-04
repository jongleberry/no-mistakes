WITH s AS (SELECT 'a' AS display_name)
SELECT pg_catalog.to_jsonb(v.*), (SELECT * FROM s)
FROM view_people v
CROSS JOIN (VALUES (1)) p(n)
WHERE v.id = 1
ORDER BY display_name;

WITH s AS (SELECT 'a' AS display_name)
(
    SELECT pg_catalog.to_jsonb(v.*), (SELECT * FROM s)
    FROM view_people v
    CROSS JOIN (VALUES (1)) p(n)
    WHERE v.id = 1
)
ORDER BY display_name;

WITH s AS (SELECT 'a' AS v)
SELECT DISTINCT ON (v) pg_catalog.to_jsonb(v.*), (SELECT * FROM s)
FROM view_people v
CROSS JOIN (VALUES (1)) p(n)
WHERE v.id = 1;

WITH s AS (SELECT 'a' AS display_name)
SELECT pg_catalog.to_jsonb(v.*), (SELECT * FROM s)
FROM view_people v
CROSS JOIN (VALUES (1)) p(n)
WHERE v.id = 1
ORDER BY v.display_name;
