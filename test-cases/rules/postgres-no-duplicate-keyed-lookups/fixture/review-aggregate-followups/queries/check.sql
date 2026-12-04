-- Parse-time aggregate ownership can produce a global row after planner folding.
SELECT (SELECT CASE WHEN FALSE THEN pg_catalog.count(i.id) ELSE 0 END
             + (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
             + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
        FROM orders i WHERE FALSE)
FROM orders o;

SELECT (SELECT (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
             + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
        FROM orders i WHERE FALSE WINDOW w AS (ORDER BY count(*)))
FROM orders o;

SELECT (SELECT DISTINCT ON (count(*))
               (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
             + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
        FROM orders i WHERE FALSE)
FROM orders o;

SELECT (SELECT public.total(i.n)
             + (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
             + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
        FROM orders i WHERE FALSE)
FROM orders o;

-- The closest level referenced by the aggregate's arguments owns it.
SELECT (SELECT (SELECT count(o.id) FROM accounts z LIMIT 1)
        + (SELECT a.n FROM accounts a WHERE a.id = p.account_id)
        + (SELECT b.n FROM accounts b WHERE b.id = p.account_id)
FROM orders o WHERE FALSE) FROM orders p;

SELECT (SELECT (SELECT public.total(o.*, pg_catalog.to_jsonb(z.*)) FROM accounts z)
        + (SELECT a.n FROM accounts a WHERE a.id = p.account_id)
        + (SELECT b.n FROM accounts b WHERE b.id = p.account_id)
FROM orders o WHERE FALSE) FROM orders p;

SELECT (SELECT (SELECT count(o.*) FILTER (WHERE pg_catalog.to_jsonb(z.*) IS NOT NULL) FROM accounts z)
        + (SELECT a.n FROM accounts a WHERE a.id = p.account_id)
        + (SELECT b.n FROM accounts b WHERE b.id = p.account_id)
FROM orders o WHERE FALSE) FROM orders p;

SELECT (SELECT (SELECT count(o.*) FILTER (WHERE EXISTS (SELECT 1 WHERE z.id > 0)) FROM accounts z)
        + (SELECT a.n FROM accounts a WHERE a.id = p.account_id)
        + (SELECT b.n FROM accounts b WHERE b.id = p.account_id)
FROM orders o WHERE FALSE) FROM orders p;

-- Neither COALESCE nor an empty window frame prunes earlier aggregate inputs.
SELECT (
  SELECT COALESCE(o.v, sum(t.x + (
    SELECT CASE WHEN o.v IS NOT NULL THEN
      (SELECT a.n FROM accounts a WHERE a.id = t.x)
      + (SELECT b.n FROM accounts b WHERE b.id = t.x)
    END
  )))
  FROM (VALUES (1)) AS t(x)
)
FROM orders o;

SELECT pg_catalog.first_value(sum(
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
  + (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
)) OVER (ROWS BETWEEN 2 FOLLOWING AND 1 FOLLOWING)
FROM orders o;

-- Empty input skips transition work but retains a potentially evaluated initPlan.
SELECT sum((SELECT a.n FROM accounts a WHERE a.id = o.account_id)
         + (SELECT b.n FROM accounts b WHERE b.id = o.account_id))
FROM orders o WHERE FALSE;

SELECT o.id FROM orders o
WHERE o.enabled IS TRUE AND o.enabled IS FALSE
  AND (SELECT 1 FROM accounts a JOIN accounts b ON b.id = a.id
       JOIN accounts c ON c.id = a.id LIMIT 1) = 1;

-- Both eager and ordinary traversal can encounter the same inner source pair.
SELECT CASE WHEN o.v IS NULL THEN (
  SELECT pg_catalog.sum(o.id) FILTER (
    WHERE (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
        = (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
  )
) ELSE 0 END
FROM orders o GROUP BY o.v;

-- An ordinary scalar call in pg_catalog cannot produce a global group.
SELECT (
  SELECT pg_catalog.version()
      || (SELECT a.n FROM accounts a WHERE a.id = o.account_id)::text
      || (SELECT b.n FROM accounts b WHERE b.id = o.account_id)::text
  FROM orders i WHERE FALSE
)
FROM orders o;

SELECT (
  SELECT pg_catalog.pg_typeof(i.id)::text
      || (SELECT a.n FROM accounts a WHERE a.id = o.account_id)::text
      || (SELECT b.n FROM accounts b WHERE b.id = o.account_id)::text
  FROM orders i WHERE FALSE
)
FROM orders o;

SELECT (
  SELECT pg_catalog.current_setting('search_path')
      || (SELECT a.n FROM accounts a WHERE a.id = o.account_id)::text
      || (SELECT b.n FROM accounts b WHERE b.id = o.account_id)::text
  FROM orders i WHERE FALSE
)
FROM orders o;

SELECT count(*) FROM orders o
WHERE (FALSE AND o.id = 1)
  AND (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
    = (SELECT b.n FROM accounts b WHERE b.id = o.account_id);

SELECT (
  SELECT pg_catalog.to_regclass('pg_catalog.pg_class')::text || pg_catalog.format_type(i.id::oid, NULL)
      || pg_catalog.has_table_privilege('pg_catalog.pg_class', 'SELECT')::text
      || pg_catalog.obj_description(i.id::oid, 'pg_class') || pg_catalog.pg_get_viewdef(i.id::oid)
      || (SELECT a.n FROM accounts a WHERE a.id = o.account_id)::text
      || (SELECT b.n FROM accounts b WHERE b.id = o.account_id)::text
  FROM orders i WHERE FALSE
)
FROM orders o;
