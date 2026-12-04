SELECT to_jsonb(v)
FROM view_people v
CROSS JOIN (
    SELECT (WITH c(score) AS (VALUES (1)) SELECT (SELECT c.* FROM c))
) d
WHERE v.id = 1;

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    SELECT 1 AS id, row_number() OVER w AS payload
    FROM (VALUES (1), (2)) p(n)
    WINDOW w AS (ORDER BY n * (to_jsonb(v.*)->>'id')::int)
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    SELECT first_value(n) OVER w2 AS id
    FROM (VALUES (1), (2)) p(n)
    WINDOW w AS (ORDER BY CASE WHEN (to_jsonb(v.*)->>'id')::int = 1 THEN n ELSE -n END),
           w2 AS (w)
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    SELECT n AS id, row_number() OVER w AS payload
    FROM (VALUES (1), (2)) p(n)
    WINDOW w AS (ORDER BY CASE WHEN (to_jsonb(v.*)->>'id')::int = 1 THEN n ELSE -n END)
    ORDER BY payload LIMIT 1
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
    SELECT 1 AS id, row_number() OVER (w) AS payload FROM (VALUES (1)) p(n)
    WINDOW w AS (ORDER BY n * (to_jsonb(v.*)->>'id')::int)
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
NATURAL LEFT JOIN (VALUES ('1'::text)) p(k)
LEFT JOIN (VALUES ('1'::text)) q(k) USING (k) AS u
JOIN LATERAL (SELECT u.k::int AS id) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v(id, k)
NATURAL LEFT JOIN (VALUES ('1'::text)) p(k)
LEFT JOIN (VALUES ('1'::text)) q(k) USING (k) AS u
JOIN LATERAL (SELECT u.k::int AS id) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
NATURAL LEFT JOIN notes p
JOIN LATERAL (
    SELECT CASE WHEN p.owner_id IS NULL THEN 2 ELSE 1 END AS id
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
NATURAL LEFT JOIN no_alias_columns p
JOIN LATERAL (
    SELECT CASE WHEN p.owner_id IS NULL THEN 2 ELSE 1 END AS id
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
NATURAL JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS id) d
WHERE id = 1;

SELECT to_jsonb(v.*)
FROM view_people v
NATURAL JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS id) d;
