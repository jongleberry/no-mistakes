SELECT v.id
FROM view_people v
LEFT JOIN notes n(renamed) ON v.id = 1
LEFT JOIN (
    (VALUES (1)) p(joined_name) CROSS JOIN (VALUES (2)) q(extra)
) j ON v.id = 1
LEFT JOIN notes m ON v.id = 1;

SELECT pg_catalog.to_jsonb(r.*)
FROM (VALUES (1, 1)) l(k, flag)
RIGHT JOIN (
    view_people v
    LEFT JOIN (VALUES (1)) p(k) ON p.k = v.id
) r USING (k)
CROSS JOIN LATERAL (
    SELECT CASE WHEN l.flag IS NULL THEN 2 ELSE 1 END AS lookup
) d
WHERE r.id = d.lookup;

SELECT v.id
FROM view_people v LEFT JOIN app.notes ON v.id = 1;

SELECT notes.id FROM notes;
