SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN (VALUES (1)) q(pick)
JOIN LATERAL (
    SELECT DISTINCT ON (pick)
           p.k AS id,
           (SELECT q.* WHERE p.k = v.id)
    FROM (VALUES (1), (2), (3)) p(k)
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN (VALUES (1)) q(pick)
JOIN LATERAL (
    SELECT DISTINCT ON (2)
           p.k AS id,
           (SELECT q.* WHERE p.k = v.id)
    FROM (VALUES (1), (2), (3)) p(k)
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN (VALUES (1)) q(pick)
JOIN LATERAL (
    SELECT DISTINCT ON (pick)
           p.k AS id,
           (SELECT q.* WHERE p.k > 1)
    FROM (VALUES (1), (2), (3)) p(k)
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (
    WITH c AS (SELECT v.*)
    SELECT p.*, c.id AS lookup
    FROM c CROSS JOIN (VALUES (0)) p(n)
) d
WHERE v.id = d.lookup;

SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (
    WITH c AS (SELECT v.*)
    (SELECT p.*, c.id AS lookup FROM c CROSS JOIN (VALUES (0)) p(n))
) d
WHERE v.id = d.lookup;

SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (SELECT v.*, 1 AS lookup) d
WHERE v.id = d.lookup;
