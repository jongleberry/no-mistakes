SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (
    WITH c(k) AS (VALUES (1))
    SELECT k AS lookup_id FROM c
) d
WHERE v.id = d.lookup_id;

WITH peer(padding) AS (VALUES (0))
SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    SELECT count(*) AS id,
           (to_jsonb(v.*)->>'id')::bigint AS bucket
    FROM ((VALUES (0,1),(0,2)) p(k,bucket) CROSS JOIN peer) j(renamed)
    GROUP BY bucket
) d USING (id);

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (
    WITH c(original) AS (VALUES (1))
    SELECT k AS lookup_id FROM c AS x(k)
) d
WHERE v.id = d.lookup_id;

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (
    WITH c(k) AS (SELECT v.id)
    SELECT k AS lookup_id FROM c
) d
WHERE v.id = d.lookup_id;
