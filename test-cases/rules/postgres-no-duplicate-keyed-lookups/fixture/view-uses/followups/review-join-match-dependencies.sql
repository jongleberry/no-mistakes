CREATE FUNCTION public.sum(boolean) RETURNS SETOF integer
LANGUAGE sql IMMUTABLE AS 'SELECT 1 WHERE $1';

SELECT to_jsonb(v.*)
FROM view_ids v
JOIN LATERAL (
    SELECT p.k AS id, sum(p.k = (to_jsonb(v.*)->>'id')::bigint) AS payload
    FROM (VALUES (1), (2)) p(k)
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    SELECT p.k AS id,
           generate_series(2::bigint, count(*)) AS payload,
           CASE WHEN p.k = (to_jsonb(v.*)->>'id')::bigint THEN 0 ELSE p.n END AS bucket
    FROM (VALUES (1,1), (1,2), (2,3), (2,4)) p(k,n)
    GROUP BY 1, 3
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_ids v,
     LATERAL (SELECT 1 AS k, (to_jsonb(v.*)->>'id')::bigint AS owner_id) l
     NATURAL RIGHT JOIN notes p
     CROSS JOIN LATERAL (
         SELECT CASE WHEN k IS NULL THEN 2 ELSE k END AS lookup
     ) d
WHERE v.id = d.lookup;

SELECT to_jsonb(v.*)
FROM view_ids v,
     LATERAL (SELECT (to_jsonb(v.*)->>'id')::bigint AS owner_id) l
     NATURAL LEFT JOIN right_peer p
     CROSS JOIN LATERAL (
         SELECT CASE WHEN p.k IS NULL THEN 2 ELSE 1 END AS lookup
     ) d
WHERE v.id = d.lookup;

SELECT to_jsonb(v.*)
FROM (VALUES (1, 1)) p(id, n)
RIGHT JOIN view_ids v USING (id)
JOIN LATERAL (
    SELECT CASE WHEN p.n IS NULL THEN 2 ELSE 1 END AS id
) d USING (id);

SELECT j.payload, j.id
FROM (
    no_alias_columns NATURAL JOIN right_peer
    CROSS JOIN view_ids v
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) p
) j
WHERE j.id = 1;

SELECT to_jsonb(v.*)
FROM view_people v(id, column3, enabled)
CROSS JOIN ((VALUES (1, 10)) p(k, n) JOIN (VALUES (1, 20)) q(k, n) USING (k)) j
WHERE v.id = 1 AND EXISTS (VALUES (j.*) ORDER BY column3);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN (
    (VALUES (1)) p(id) LEFT JOIN (VALUES (2)) q(n) ON false
) j(k, m) ON v.id = COALESCE(j.k, 0);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN (
    (VALUES (1)) p(id) LEFT JOIN (VALUES (2)) q(n) ON false
) j(k, m) ON v.id = COALESCE(j.m, 1);

SELECT to_jsonb(v.*)
FROM view_people v(id, column3, enabled)
CROSS JOIN ((VALUES (1, 10)) p(k, n) NATURAL JOIN (VALUES (1, 10, 1)) q(k, n, m)) j
WHERE v.id = 1 AND EXISTS (VALUES (j.*) ORDER BY column3);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN (
    ((VALUES (1)) p(id) CROSS JOIN (VALUES (2)) q(n)) nested(k, m)
    LEFT JOIN (VALUES (0)) r(o) ON false
) j(k) ON v.id = COALESCE(j.o, 1);

SELECT to_jsonb(v.*)
FROM view_ids v
JOIN LATERAL (
    SELECT pg_catalog.row_number() OVER w AS id
    WINDOW w AS (ROWS BETWEEN (SELECT (to_jsonb(v.*)->>'id')::bigint) PRECEDING AND CURRENT ROW)
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_ids v
JOIN LATERAL (
    SELECT pg_catalog.first_value(n) OVER w AS id
    FROM (VALUES (1), (2)) p(n)
    WINDOW w AS (ORDER BY n ROWS BETWEEN (SELECT (to_jsonb(v.*)->>'id')::bigint) PRECEDING AND CURRENT ROW)
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_ids v
JOIN LATERAL (
    SELECT pg_catalog.row_number() OVER w AS id, pg_catalog.first_value(n) OVER w AS payload
    FROM (VALUES (1), (2)) p(n)
    WINDOW w AS (ORDER BY n ROWS BETWEEN (SELECT (to_jsonb(v.*)->>'id')::bigint) PRECEDING AND CURRENT ROW)
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_ids v
JOIN LATERAL (
    SELECT (SELECT 1 FROM (VALUES (1)) p(n)
            WINDOW unused AS (ORDER BY (SELECT (to_jsonb(v.*)->>'id')::bigint))) AS id
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_ids v
JOIN LATERAL (
    SELECT (SELECT pg_catalog.row_number() OVER w
            FROM (VALUES (1)) p(n)
            WINDOW w AS (ORDER BY (SELECT (to_jsonb(v.*)->>'id')::bigint))) AS id
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_ids v
JOIN LATERAL ((
    SELECT 1 AS id
    FROM (VALUES (1),(2)) p(n)
    ORDER BY CASE WHEN p.n = (SELECT (to_jsonb(v.*)->>'id')::bigint) THEN 0 ELSE 1 END
)) d USING (id);

SELECT to_jsonb(v.*)
FROM view_ids v
JOIN LATERAL ((
    SELECT p.n AS id
    FROM (VALUES (1),(2)) p(n)
    ORDER BY CASE WHEN p.n = (SELECT (to_jsonb(v.*)->>'id')::bigint) THEN 0 ELSE 1 END
) LIMIT 1) d USING (id);

SELECT to_jsonb(v.*)
FROM view_ids v
JOIN (
   (VALUES (1)) p(id) INNER JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) d ON TRUE
) j USING (id);

SELECT to_jsonb(v.*)
FROM view_ids v
JOIN (
   (VALUES (1),(2)) p(id) INNER JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) d
   ON p.id = (d.payload->>'id')::bigint
) j USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    SELECT 1 AS id
    FROM (VALUES (1), (2)) p(n)
    GROUP BY p.n
    ORDER BY pg_catalog.sum(p.n * (SELECT (to_jsonb(v.*)->>'id')::bigint))
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    SELECT p.n AS id
    FROM (VALUES (1), (2)) p(n)
    GROUP BY p.n
    ORDER BY pg_catalog.sum(CASE WHEN p.n = (SELECT (to_jsonb(v.*)->>'id')::bigint) THEN 0 ELSE 1 END)
    LIMIT 1
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN (VALUES (0)) fallback(pick)
JOIN LATERAL (
    WITH s AS (SELECT 1 AS pick)
    SELECT p.k AS id, (SELECT * FROM s WHERE p.k = (SELECT (to_jsonb(v.*)->>'id')::bigint))
    FROM (VALUES (1), (2)) p(k)
    ORDER BY pick DESC NULLS LAST
    LIMIT 1
) d USING (id);

SELECT to_jsonb(v.*)
FROM (VALUES (1, 1)) l(id, marker)
NATURAL RIGHT JOIN view_people v
JOIN LATERAL (
    SELECT CASE WHEN l.marker IS NULL THEN 2 ELSE 1 END AS id
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN (
    ((VALUES (1)) p(id) LEFT JOIN (VALUES (2)) q(n) ON false) x(k, m)
    CROSS JOIN (VALUES (0)) r(t)
) j ON v.id = COALESCE(j.k, 0);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN (
    ((VALUES (1)) p(id) LEFT JOIN (VALUES (2)) q(n) ON false) x(k, m)
    CROSS JOIN (VALUES (0)) r(t)
) j ON v.id = COALESCE(j.m, 1);

SELECT (
    SELECT to_jsonb(view_people.*)
    FROM view_people
    WHERE public.view_people.id = 1
)
FROM public.view_people;

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (
    SELECT 1 AS lookup_id, pg_catalog.to_jsonb(v.*) AS payload, 0 AS payload
) d
WHERE v.id = d.lookup_id;

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (
    SELECT (pg_catalog.to_jsonb(v.*)->>'id')::bigint AS lookup_id, 1 AS payload, 0 AS payload
) d
WHERE v.id = d.lookup_id;

SELECT to_jsonb(v.*)
FROM view_people v,
     notes p
     NATURAL LEFT JOIN LATERAL (
         SELECT 1 AS k, (to_jsonb(v.*)->>'id')::bigint AS owner_id
     ) q
     CROSS JOIN LATERAL (
         SELECT CASE WHEN k IS NULL THEN 2 ELSE k END AS lookup
     ) d
WHERE v.id = d.lookup;

SELECT to_jsonb(v.*)
FROM view_people v
WHERE v.id = 1
WINDOW w AS (PARTITION BY to_jsonb(v.*))
ORDER BY pg_catalog.row_number() OVER w;

SELECT to_jsonb(view_people.*), to_jsonb(public.view_people.*)
FROM view_people
CROSS JOIN (VALUES (1)) p(n)
WHERE view_people.id = 1;

SELECT to_jsonb(public.view_people.*)
FROM view_people
CROSS JOIN (VALUES (1)) p(n)
WHERE view_people.id = 1;

SELECT to_jsonb(ctid)
FROM view_people AS ctid, view_summary AS n(x)
WHERE ctid.id = 1;

SELECT (
    SELECT to_jsonb(public.view_people.*)
    FROM view_people
    WHERE view_people.id = 1
)
FROM public.view_people
CROSS JOIN (VALUES (1)) p(n)
WHERE public.view_people.id = 1;
