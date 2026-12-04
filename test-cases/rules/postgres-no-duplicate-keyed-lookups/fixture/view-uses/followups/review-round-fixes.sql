-- Explicit column aliases on lateral outputs preserve positional mapping under USING and CROSS JOIN.
SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (SELECT 1 AS id, (to_jsonb(v.*)->>'id')::int AS other) q(x, id) USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (SELECT 1 AS id, (to_jsonb(v.*)->>'id')::int AS other) q(x, id)
WHERE v.id = q.id;

SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (SELECT 1 AS id, (to_jsonb(v.*)->>'id')::int AS other) q(x, id)
WHERE v.id = q.x;

-- CTE-backed scalar output labels resolve inside GROUP BY, ORDER BY, and DISTINCT ON.
SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN (VALUES (0)) fallback(bucket)
JOIN LATERAL (
    WITH s AS (SELECT 1 AS bucket)
    SELECT p.k AS id,
           (SELECT * FROM s WHERE p.k = v.id OR p.n = 1)
    FROM (VALUES (1, 1), (1, 2), (2, 1), (2, 2)) p(k, n)
    GROUP BY 1, bucket
    HAVING count(*) = 2
) d USING (id);

WITH s AS (SELECT 1 AS bucket)
SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN (VALUES (0)) fallback(bucket)
JOIN LATERAL (
    SELECT p.k AS id,
           (SELECT * FROM s WHERE p.k = v.id OR p.n = 1)
    FROM (VALUES (1, 1), (1, 2), (2, 1), (2, 2)) p(k, n)
    GROUP BY 1, bucket
    HAVING count(*) = 2
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    WITH s AS (SELECT 1 AS bucket)
    SELECT p.k AS id,
           (SELECT * FROM s WHERE p.k = v.id)
    FROM (VALUES (1), (2)) p(k)
    ORDER BY bucket
    LIMIT 1
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    WITH s AS (SELECT 1 AS bucket)
    SELECT DISTINCT ON (bucket) p.k AS id,
           (SELECT * FROM s WHERE p.k = v.id)
    FROM (VALUES (1), (2)) p(k)
    ORDER BY bucket
) d USING (id);

-- Single-column isolation covers VALUES without LIMIT and wildcards with ORDER BY without LIMIT.
SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    VALUES (1, (to_jsonb(v.*)->>'id')::int)
) d(id, dep) USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    VALUES ((to_jsonb(v.*)->>'id')::int, 1)
) d(id, dep) USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (
    SELECT 1 AS lookup, v.*
    ORDER BY 1
) d
WHERE v.id = d.lookup;

SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (
    SELECT 1 AS lookup, v.*
    ORDER BY 1
    LIMIT 1
) d
WHERE v.id = d.lookup;

-- NATURAL outer joins track CTE common columns, independent disjoint CTEs, and opaque CTEs.
WITH peer(display_name, marker) AS (VALUES ('a', 1))
SELECT to_jsonb(v.*)
FROM view_people v
NATURAL LEFT JOIN peer p
CROSS JOIN LATERAL (
    SELECT CASE WHEN p.marker IS NULL THEN 2 ELSE 1 END AS lookup
) d
WHERE v.id = d.lookup;

WITH peer(unrelated, marker) AS (VALUES (1, 1))
SELECT to_jsonb(v.*)
FROM view_people v
NATURAL LEFT JOIN peer p
CROSS JOIN LATERAL (
    SELECT CASE WHEN p.marker IS NULL THEN 2 ELSE 1 END AS lookup
) d
WHERE v.id = d.lookup;

WITH peer AS (SELECT * FROM notes)
SELECT to_jsonb(v.*)
FROM view_people v
NATURAL LEFT JOIN peer p
CROSS JOIN LATERAL (
    SELECT CASE WHEN p.display_name IS NULL THEN 2 ELSE 1 END AS lookup
) d
WHERE v.id = d.lookup;

WITH peer(display_name, marker) AS (VALUES ('a', 1))
SELECT to_jsonb(v.*)
FROM peer p
NATURAL RIGHT JOIN view_people v
CROSS JOIN LATERAL (
    SELECT CASE WHEN p.marker IS NULL THEN 2 ELSE 1 END AS lookup
) d
WHERE v.id = d.lookup;

-- Shared NATURAL dependencies cover uncataloged peers, ordinal=0 renames, opaque derived joins, and merged USING exclusions.
SELECT to_jsonb(v.*)
FROM view_people v
NATURAL LEFT JOIN (SELECT * FROM notes) p
CROSS JOIN LATERAL (
    SELECT CASE WHEN p.display_name IS NULL THEN 2 ELSE 1 END AS lookup
) d
WHERE v.id = d.lookup;

SELECT to_jsonb(v.*)
FROM view_people v
NATURAL LEFT JOIN missing_peer p
CROSS JOIN LATERAL (
    SELECT CASE WHEN p.col IS NULL THEN 2 ELSE 1 END AS lookup
) d
WHERE v.id = d.lookup;

SELECT to_jsonb(v.*)
FROM view_people v
NATURAL LEFT JOIN no_alias_columns p(renamed_col)
CROSS JOIN LATERAL (
    SELECT CASE WHEN p.renamed_col IS NULL THEN 2 ELSE 1 END AS lookup
) d
WHERE v.id = d.lookup;

SELECT to_jsonb(v.*)
FROM view_people v
NATURAL LEFT JOIN right_peer p(renamed_col)
CROSS JOIN LATERAL (
    SELECT CASE WHEN p.renamed_col IS NULL THEN 2 ELSE 1 END AS lookup
) d
WHERE v.id = d.lookup;

SELECT to_jsonb(v.*)
FROM (view_people v JOIN view_ids w USING (id))
NATURAL LEFT JOIN notes p(id, owner_id)
WHERE p.id = 1;

SELECT to_jsonb(v.*)
FROM (view_ids v JOIN LATERAL (SELECT 1) u ON true)
NATURAL RIGHT JOIN (VALUES (1)) p(id)
WHERE v.id = 1;

SELECT to_jsonb(v.*)
FROM view_people v
LEFT JOIN notes n USING (id)
WHERE id = 1 AND n.owner_id IS NOT NULL;

SELECT to_jsonb(v.*)
FROM notes n
LEFT JOIN view_people v ON v.id = 1;
