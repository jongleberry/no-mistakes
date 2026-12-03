-- [1] NestedJoin single-column scalar subquery output label
SELECT to_jsonb(v.*)
FROM view_ids v
CROSS JOIN LATERAL (
    SELECT (SELECT j.* FROM ((SELECT v.id AS id) l NATURAL JOIN (SELECT 1 AS id) r) j)
) d
WHERE d.id = 1;

SELECT to_jsonb(v.*)
FROM view_ids v
CROSS JOIN LATERAL (
    SELECT (SELECT j.* FROM ((SELECT 1 AS id) l NATURAL JOIN (SELECT 1 AS id) r) j)
) d
WHERE d.id = v.id;

-- [4] Schema-qualified predicate does not satisfy unaliased USING (id), plus merged coverage
SELECT to_jsonb(view_ids.*)
FROM (view_ids JOIN LATERAL (SELECT view_ids.id AS id) l USING (id) AS u)
WHERE other.view_ids.id = 1;

SELECT to_jsonb(v.*)
FROM (view_ids v JOIN notes n USING (id))
LEFT JOIN right_peer r ON id = r.k
WHERE id = n.owner_id AND id = r.k AND (id = 1 OR r.k IS NULL);

-- [5] NestedJoin with explicit column aliases over opaque factor exposes bare alias in LATERAL
SELECT to_jsonb(v.*)
FROM view_ids v
CROSS JOIN (
    (notes a CROSS JOIN my_fn(1) q) inner_j(k, payload)
    CROSS JOIN (SELECT 1 AS extra) r
) j
CROSS JOIN LATERAL (SELECT k FROM (VALUES (0)) z(n)) d
WHERE d.k = v.id;

-- [6] Column-specific LATERAL dependency stays isolated to its output column when joined
SELECT to_jsonb(v.*)
FROM view_ids v
CROSS JOIN LATERAL (
    SELECT a.id, to_jsonb(v.*) AS payload
    FROM notes a
) j
WHERE j.id = v.id;

-- [7] Inner SetExpr::Query LIMIT propagates row selection to outer ORDER BY
SELECT to_jsonb(v.*)
FROM view_ids v
CROSS JOIN LATERAL (
    ((SELECT v.id AS pick FROM (VALUES (1)) t LIMIT 1)) ORDER BY pick
) d
WHERE d.pick = 1;

SELECT to_jsonb(v.*)
FROM view_ids v
CROSS JOIN LATERAL (
    ((SELECT to_jsonb(v.*) AS pick, 1 AS id FROM (VALUES (1)) t)) ORDER BY pick
) d
WHERE d.id = v.id;

-- [8] Outer CTE column layout is visible inside LATERAL projection output uses
WITH s AS (SELECT 7 AS marker)
SELECT to_jsonb(v.*)
FROM view_ids v
JOIN LATERAL (
    SELECT 1 AS id, s.*, to_jsonb(v.*) AS payload FROM s
) d USING (id);

WITH s AS (SELECT 7 AS marker)
SELECT to_jsonb(v.*)
FROM view_ids v
JOIN LATERAL (
    SELECT 1 AS id, s.* FROM s WHERE v.id = 1
) d USING (id);

-- [9] NATURAL FULL JOIN null-match and catalog presence behavior
SELECT to_jsonb(v.*)
FROM view_ids v
CROSS JOIN LATERAL (
    SELECT j.owner_id
    FROM notes j
    NATURAL FULL JOIN (SELECT 1 AS id, 2 AS r FROM view_ids WHERE view_ids.id = 1) s
) outer_j
WHERE outer_j.owner_id = v.id;

SELECT to_jsonb(v.*)
FROM view_ids v
CROSS JOIN LATERAL (
    SELECT j.r
    FROM (SELECT 1 AS id) l
    NATURAL FULL JOIN (SELECT 1 AS id, f() AS r) j
) outer_j
WHERE outer_j.r = v.id;

SELECT to_jsonb(v.*)
FROM view_ids v
CROSS JOIN LATERAL (
    SELECT j.k
    FROM (SELECT 1 AS id, v.id AS k FROM view_ids inner_v WHERE inner_v.id = 1) j
    NATURAL LEFT JOIN (SELECT 1 AS id) l
    NATURAL FULL JOIN (SELECT 1 AS id) r
) outer_j
WHERE outer_j.k = 1;

-- CTE scope resolved_columns, alias_columns, and nested CTE lookup coverage
WITH a AS (SELECT id FROM view_ids),
     b AS (WITH inner_b AS (SELECT id FROM a) SELECT id FROM inner_b),
     c(first_col, second_col) AS (SELECT * FROM no_alias_columns)
SELECT to_jsonb(v.*), c_ref.second_col
FROM view_ids v
JOIN b p(renamed_id) ON p.renamed_id = v.id
CROSS JOIN c AS c_ref(first_renamed);

-- An explicit alias in an opaque join takes precedence over a same-named row.
SELECT to_jsonb(v.*)
FROM view_ids v
CROSS JOIN (
    right_peer p
    CROSS JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS lookup_key) q
) j(x, k)
CROSS JOIN LATERAL (SELECT k AS id FROM (VALUES (0)) AS k(n)) d
WHERE v.id = d.id;

-- Sorting a parenthesized limited input makes the sort key a row dependency.
SELECT to_jsonb(v.*)
FROM view_ids v
CROSS JOIN LATERAL (
    ((SELECT to_jsonb(v.*) AS pick, 1 AS id FROM (VALUES (1)) t LIMIT 1)) ORDER BY pick
) d
WHERE d.id = v.id;

SELECT to_jsonb(v)
FROM view_people v
CROSS JOIN (VALUES (1)) p(score)
CROSS JOIN LATERAL (SELECT (SELECT p.*)) d
WHERE v.id = 1;

SELECT to_jsonb(v)
FROM view_people v
CROSS JOIN (SELECT * FROM no_alias_columns) p
CROSS JOIN LATERAL (SELECT (SELECT p.*)) d
WHERE v.id = 1;

SELECT pg_catalog.to_jsonb(v.*)
FROM no_alias_columns p
NATURAL LEFT JOIN view_people v(id, k)
CROSS JOIN LATERAL (SELECT k AS lookup) d
WHERE v.id = d.lookup;
