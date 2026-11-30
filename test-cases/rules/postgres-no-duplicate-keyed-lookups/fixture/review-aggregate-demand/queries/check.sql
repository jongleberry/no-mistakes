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

SELECT (
  SELECT COALESCE(o.v, pg_catalog.sum(t.x + (
    SELECT CASE WHEN o.v IS NOT NULL THEN
      (SELECT a.id FROM accounts a WHERE a.id = t.x)
      + (SELECT b.id FROM accounts b WHERE b.id = t.x)
    END
  )))
  FROM (VALUES (1)) AS t(x)
)
FROM (VALUES (1), (NULL::integer)) AS o(v);

SELECT
  (SELECT count(o.*) FILTER (WHERE z.* IS NOT NULL) FROM accounts z),
  a.id, b.id
FROM orders o
LEFT JOIN accounts a ON a.id = o.account_id
LEFT JOIN accounts b ON b.id = o.account_id
WHERE false;

SELECT
  (SELECT count(o.*) FILTER (WHERE z.id IS NOT NULL) FROM accounts z),
  a.id, b.id
FROM orders o
LEFT JOIN accounts a ON a.id = o.account_id
LEFT JOIN accounts b ON b.id = o.account_id
WHERE false;

SELECT public.total(
  CASE WHEN o.enabled IS FALSE THEN
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
    + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
  ELSE 0 END
)
FROM orders o
GROUP BY ROLLUP(o.enabled, o.account_id)
HAVING o.enabled IS TRUE;

-- This aggregate belongs to the distant query. The intervening filter
-- still prevents its lookup expressions from producing any rows.
SELECT (
  SELECT (SELECT pg_catalog.sum(o.id))
       + (SELECT a.id FROM accounts a WHERE a.id = o.id)
       + (SELECT b.id FROM accounts b WHERE b.id = o.id)
  WHERE false
)
FROM orders o
GROUP BY o.id;

-- HAVING creates a global row even with no aggregate and no input rows.
SELECT (
  SELECT (SELECT a.id FROM accounts a WHERE a.id = o.id)
       + (SELECT b.id FROM accounts b WHERE b.id = o.id)
  FROM orders i
  WHERE o.enabled IS FALSE
  HAVING true
)
FROM orders o
WHERE o.enabled IS TRUE;

-- Explicit nonempty grouping keys still need input rows.
SELECT (
  SELECT (SELECT a.id FROM accounts a WHERE a.id = o.id)
       + (SELECT b.id FROM accounts b WHERE b.id = o.id)
  FROM orders i
  WHERE o.enabled IS FALSE
  GROUP BY i.id
  HAVING true
)
FROM orders o
WHERE o.enabled IS TRUE;

-- An explicitly empty grouping set still produces its global row.
SELECT (
  SELECT (SELECT a.id FROM accounts a WHERE a.id = o.id)
       + (SELECT b.id FROM accounts b WHERE b.id = o.id)
  FROM orders i
  WHERE o.enabled IS FALSE
  GROUP BY ()
)
FROM orders o
WHERE o.enabled IS TRUE;

-- The local function can be a user-defined aggregate and return a group.
SELECT (
  SELECT public.total(i.id)
       + (SELECT a.id FROM accounts a WHERE a.id = o.id)
       + (SELECT b.id FROM accounts b WHERE b.id = o.id)
  FROM orders i
  WHERE o.enabled IS FALSE
)
FROM orders o
WHERE o.enabled IS TRUE;
