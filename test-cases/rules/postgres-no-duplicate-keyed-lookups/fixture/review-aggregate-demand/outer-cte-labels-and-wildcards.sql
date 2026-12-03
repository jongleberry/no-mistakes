SELECT pg_catalog.sum((
    WITH c(n) AS (VALUES (1))
    SELECT (SELECT * FROM c)
    ORDER BY n
));

SELECT pg_catalog.sum((
    WITH c(n) AS (VALUES (1))
    SELECT (SELECT * FROM c)
    ORDER BY outer_col
))
FROM (VALUES (1)) outer_t(outer_col);

SELECT pg_catalog.count((
    WITH c(n) AS (VALUES (1))
    SELECT (SELECT * FROM c)
    GROUP BY n
));

SELECT (SELECT count((SELECT a.*)))
FROM (VALUES (1)) a(n);

SELECT (SELECT count((SELECT a.*)) FROM (VALUES (1)) b)
FROM (VALUES (1)) a(n);

SELECT (SELECT count((SELECT a.*)) FROM (VALUES (1)) a(n))
FROM (VALUES (1)) outer_t(x);

(SELECT count(n) FROM (VALUES (1)) a(n)) LIMIT 1;

SELECT 1
FROM (VALUES (1)) outer_t(x)
WHERE EXISTS (
    SELECT 1
    FROM (VALUES (2)) child_t(z)
    HAVING count(outer_t.*) > 0
);
SELECT pg_catalog.count((WITH a(k) AS (VALUES (1)), b AS (SELECT (SELECT * FROM a)) SELECT (SELECT * FROM b) ORDER BY k));
SELECT pg_catalog.count((SELECT (p).k FROM (VALUES (1)) p(k)));
SELECT pg_catalog.count((SELECT (p).k)) FROM (VALUES (1)) p(k);
