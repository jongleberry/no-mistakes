SELECT pg_catalog.to_jsonb(a.*)
FROM (view_people v CROSS JOIN (VALUES (0)) r(aux)) a
LEFT JOIN (VALUES (1)) p(k) ON FALSE
WHERE a.id = COALESCE(p.k, 1);

SELECT pg_catalog.to_jsonb(a.*)
FROM (view_people v CROSS JOIN (VALUES (0)) r(aux)) a
CROSS JOIN (VALUES (1)) p(k)
WHERE a.id = COALESCE(p.k, 1);

SELECT d.id
FROM view_people v CROSS JOIN LATERAL (
    SELECT n AS id, n * v.id AS score
    FROM (VALUES (1), (2)) p(n)
    ORDER BY 2 LIMIT 1
) d;

SELECT d.id
FROM view_people v CROSS JOIN LATERAL (
    SELECT n AS id, n * v.id AS score
    FROM (VALUES (1), (2)) p(n)
    ORDER BY 1 LIMIT 1
) d;
