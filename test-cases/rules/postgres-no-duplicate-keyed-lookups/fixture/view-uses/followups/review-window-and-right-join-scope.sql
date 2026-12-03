SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    (SELECT p.k AS id
     FROM (VALUES (1), (2)) p(k)
     WINDOW w AS (ORDER BY (p.k = v.id) DESC))
    ORDER BY pg_catalog.row_number() OVER w
    LIMIT 1
) d USING (id);

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    WITH c AS (
        SELECT pg_catalog.row_number() OVER w AS n
        FROM (VALUES (1)) s(n)
        WINDOW w AS (ORDER BY s.n)
    )
    (SELECT c.n AS id, pg_catalog.row_number() OVER w AS payload
     FROM c
     WINDOW w AS (ORDER BY v.id))
) d USING (id);

SELECT pg_catalog.to_jsonb(v.*)
FROM (VALUES (1)) p(k)
NATURAL RIGHT JOIN view_people v(id, k)
CROSS JOIN LATERAL (SELECT k AS lookup) d
WHERE v.id = d.lookup;

SELECT pg_catalog.to_jsonb(v.*)
FROM (VALUES (1)) p(k)
NATURAL FULL JOIN view_people v(id, k)
CROSS JOIN LATERAL (SELECT k AS lookup) d
WHERE v.id = d.lookup;

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (
    SELECT p.*
    FROM (VALUES (1), (2)) p(k)
    WHERE p.k = (pg_catalog.to_jsonb(v.*)->>'id')::int
)
CROSS JOIN LATERAL (SELECT k AS id) d
WHERE v.id = d.id;

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
CROSS JOIN (VALUES (1)) q(pick)
CROSS JOIN LATERAL (
    SELECT p.k AS id,
           (SELECT q.* WHERE p.k = (pg_catalog.to_jsonb(v.*)->>'id')::int)
    FROM (VALUES (1), (2)) p(k)
    ORDER BY pick DESC NULLS LAST
    LIMIT 1
) d
WHERE v.id = d.id;

SELECT to_jsonb(v.*)
FROM view_ids v,
     (SELECT * FROM (VALUES (0)) p(marker)) l
     NATURAL LEFT JOIN LATERAL (SELECT v.id AS k) r
     CROSS JOIN LATERAL (SELECT k AS lookup) d
WHERE v.id = d.lookup;
