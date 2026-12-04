SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
CROSS JOIN (VALUES (1)) q(bucket)
JOIN LATERAL (
    SELECT p.k AS id,
           (SELECT q.*
            WHERE p.k = (pg_catalog.to_jsonb(v.*)->>'id')::int OR p.n = 1)
    FROM (VALUES (1,1), (1,2), (2,1), (2,2)) p(k,n)
    GROUP BY 1, bucket
    HAVING count(*) = 2
) d(id, payload) USING (id);

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    SELECT p.k AS id
    FROM (VALUES (1), (2)) p(k)
    GROUP BY p.k, pg_catalog.generate_series(
        1, CASE WHEN p.k = (pg_catalog.to_jsonb(v.*)->>'id')::int
                THEN 1 ELSE 0 END
    )
) d USING (id);

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    SELECT p.k AS id
    FROM (VALUES (1), (2)) p(k)
    GROUP BY p.k, pg_catalog.abs(p.k - v.id)
) d USING (id);

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
CROSS JOIN (VALUES (1)) q(bucket)
JOIN LATERAL (
    SELECT p.k AS id,
           (SELECT q.*
            WHERE p.k = (pg_catalog.to_jsonb(v.*)->>'id')::int OR p.n = 1)
    FROM (VALUES (1,1), (1,2), (2,1), (2,2)) p(k,n)
    GROUP BY 1, 2
    HAVING count(*) = 2
) d(id, payload) USING (id);

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
CROSS JOIN (VALUES (1)) q(bucket)
JOIN LATERAL (
    SELECT p.k AS id,
           (SELECT q.* WHERE p.k = (pg_catalog.to_jsonb(v.*)->>'id')::int)
    FROM (VALUES (1,0), (1,0), (2,0), (2,0)) p(k,bucket)
    GROUP BY 1, bucket
    HAVING count(*) = 2
) d(id, payload) USING (id);
