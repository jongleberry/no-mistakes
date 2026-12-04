CREATE FUNCTION public.sum(text) RETURNS text LANGUAGE sql AS 'SELECT $1';

SELECT CASE WHEN o.enabled
  THEN sum((SELECT a.n FROM accounts a WHERE a.id = o.account_id)::text)
  ELSE sum((SELECT b.n FROM accounts b WHERE b.id = o.account_id)::text)
END FROM orders o;

SELECT CASE WHEN o.enabled
  THEN pg_catalog.sum((SELECT a.n FROM accounts a WHERE a.id = o.account_id))
  ELSE pg_catalog.sum((SELECT b.n FROM accounts b WHERE b.id = o.account_id))
END FROM orders o GROUP BY o.enabled;

SELECT
  (SELECT pg_catalog.sum(o.n) FILTER (WHERE (SELECT inner_n > 0))
   FROM (VALUES (1)) AS i(inner_n)),
  (SELECT a.n FROM accounts a WHERE a.id = 1),
  (SELECT b.n FROM accounts b WHERE b.id = 1)
FROM (VALUES (10)) AS o(n)
WHERE false;

SELECT
  (SELECT pg_catalog.sum(o.n) FILTER (WHERE (SELECT i.inner_n > 0))
   FROM (VALUES (1)) AS i(inner_n)),
  (SELECT a.n FROM accounts a WHERE a.id = 1),
  (SELECT b.n FROM accounts b WHERE b.id = 1)
FROM (VALUES (10)) AS o(n)
WHERE false;
