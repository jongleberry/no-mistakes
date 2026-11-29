SELECT pg_catalog.count(EXISTS (
    SELECT pg_catalog.sum(o.id) FILTER (
        WHERE (SELECT a.id FROM accounts a WHERE a.id = o.account_id)
              = (SELECT b.id FROM accounts b WHERE b.id = o.account_id)
    )
)) OVER (ROWS BETWEEN 2 FOLLOWING AND 1 FOLLOWING)
FROM orders o;

SELECT pg_catalog.count((
    SELECT pg_catalog.sum(o.id) FILTER (
        WHERE (SELECT a.id FROM accounts a WHERE a.id = o.account_id)
              = (SELECT b.id FROM accounts b WHERE b.id = o.account_id)
    )
)) OVER (ROWS BETWEEN 2 FOLLOWING AND 1 FOLLOWING)
FROM orders o;

SELECT CASE WHEN o.v IS NULL THEN (
    SELECT pg_catalog.count(*)
        + (SELECT a.id FROM accounts a WHERE a.id = o.id)
        + (SELECT b.id FROM accounts b WHERE b.id = o.id)
    FROM (VALUES (1)) AS t(x)
    WHERE o.v IS NOT NULL
) END
FROM (VALUES (NULL::integer, 1)) AS o(v, id);

SELECT CASE WHEN o.v IS NULL THEN (
    SELECT pg_catalog.sum(
        t.x + (SELECT a.id FROM accounts a WHERE a.id = o.id)
        + (SELECT b.id FROM accounts b WHERE b.id = o.id)
    )
    FROM (VALUES (1)) AS t(x)
    WHERE o.v IS NOT NULL
) END
FROM (VALUES (NULL::integer, 1)) AS o(v, id);
