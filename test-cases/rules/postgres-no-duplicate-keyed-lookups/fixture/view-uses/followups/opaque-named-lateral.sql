SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (
    SELECT p.*, 0 AS payload
    FROM (VALUES (1), (2)) p(k)
    WHERE p.k = (pg_catalog.to_jsonb(v.*)->>'id')::int
) r
CROSS JOIN LATERAL (
    SELECT k AS id FROM (VALUES (0)) k(n)
) d
WHERE v.id = d.id;

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (
    SELECT p.*, 0 AS payload
    FROM (VALUES (1), (2)) p(k)
    WHERE p.k = (pg_catalog.to_jsonb(v.*)->>'id')::int
) r
CROSS JOIN LATERAL (
    SELECT k AS id FROM (VALUES (0)) k(k)
) d
WHERE v.id = d.id;
