SELECT pg_catalog.to_jsonb(v.*)
FROM (VALUES (1, 1)) l(k, flag)
RIGHT JOIN (
    view_people v
    LEFT JOIN (VALUES (1)) p(k) ON p.k = v.id
) USING (k)
CROSS JOIN LATERAL (
    SELECT CASE WHEN l.flag IS NULL THEN 2 ELSE 1 END AS lookup
) d
WHERE v.id = d.lookup;

SELECT pg_catalog.to_jsonb(v.*)
FROM (VALUES (1, 1)) l(k, flag)
RIGHT JOIN (
    view_people v
    LEFT JOIN (VALUES (1)) p(k) ON TRUE
) USING (k)
CROSS JOIN LATERAL (
    SELECT CASE WHEN l.flag IS NULL THEN 2 ELSE 1 END AS lookup
) d
WHERE v.id = d.lookup;
