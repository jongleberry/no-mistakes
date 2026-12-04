SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    SELECT p.k AS id
    FROM (VALUES (1,1), (1,2), (2,3), (2,4)) p(k,n)
    GROUP BY p.k,
             CASE WHEN p.k = (pg_catalog.to_jsonb(v.*)->>'id')::int
                  THEN 0 ELSE p.n END
    ORDER BY pg_catalog.generate_series(2::bigint, pg_catalog.count(*))
) d USING (id);

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    SELECT p.k AS id
    FROM (VALUES (1,1), (1,2), (2,3), (2,4)) p(k,n)
    GROUP BY p.k,
             CASE WHEN p.k = (pg_catalog.to_jsonb(v.*)->>'id')::int
                  THEN 0 ELSE p.n END
    ORDER BY pg_catalog.count(*)
) d USING (id);

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    SELECT p.k AS id
    FROM (VALUES (1,1), (1,2), (2,3), (2,4)) p(k,n)
    GROUP BY p.k,
             CASE WHEN p.k = (pg_catalog.to_jsonb(v.*)->>'id')::int
                  THEN 0 ELSE p.n END
    ORDER BY pg_catalog.generate_series(2::bigint, pg_catalog.count(*) OVER ())
) d USING (id);

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    SELECT (SELECT pg_catalog.sum(n)) AS id,
           CASE WHEN (pg_catalog.to_jsonb(v.*)->>'id')::int = 2
                THEN 0 ELSE p.seq END AS bucket
    FROM peer p
    GROUP BY 2
) d USING (id);

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    SELECT (SELECT pg_catalog.sum(n) FROM (VALUES (1)) child(n)) AS id,
           CASE WHEN (pg_catalog.to_jsonb(v.*)->>'id')::int = 2
                THEN 0 ELSE p.seq END AS bucket
    FROM peer p
    GROUP BY 2
) d USING (id);
