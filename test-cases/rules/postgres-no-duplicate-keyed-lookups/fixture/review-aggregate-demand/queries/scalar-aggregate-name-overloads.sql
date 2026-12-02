CREATE FUNCTION public.sum(text) RETURNS text
LANGUAGE sql IMMUTABLE AS 'SELECT $1';

SELECT (
  SELECT pg_catalog.count(*)::text
      || sum((SELECT a.n FROM accounts a WHERE a.id = o.account_id)::text)
      || (SELECT b.n FROM accounts b WHERE b.id = o.account_id)::text
  FROM orders i WHERE false
)
FROM orders o;

SELECT (
  SELECT pg_catalog.count(*)::text
      || public.sum((SELECT a.n FROM accounts a WHERE a.id = o.account_id)::text)
      || (SELECT b.n FROM accounts b WHERE b.id = o.account_id)::text
  FROM orders i WHERE false
)
FROM orders o;

SELECT (
  SELECT pg_catalog.count(*)::text
      || pg_catalog.sum((SELECT a.n FROM accounts a WHERE a.id = o.account_id) + i.account_id)::text
      || (SELECT b.n FROM accounts b WHERE b.id = o.account_id)::text
  FROM orders i WHERE false
)
FROM orders o;

CREATE FUNCTION public.sum(varchar) RETURNS text
LANGUAGE sql IMMUTABLE AS 'SELECT $1::text';

SELECT (
  SELECT pg_catalog.count(*)::text
      || sum((SELECT a.n FROM accounts a WHERE a.id = o.account_id)::varchar)
      || (SELECT b.n FROM accounts b WHERE b.id = o.account_id)::text
  FROM orders i WHERE false
)
FROM orders o;

CREATE FUNCTION public.max(boolean) RETURNS text
LANGUAGE sql IMMUTABLE AS 'SELECT $1::text';

SELECT (
  SELECT pg_catalog.count(*)::text
      || max((SELECT a.n FROM accounts a WHERE a.id = o.account_id)::int::boolean)
      || (SELECT b.n FROM accounts b WHERE b.id = o.account_id)::text
  FROM orders i WHERE false
)
FROM orders o;

SELECT (
  SELECT pg_catalog.count(*)::text
      || pg_catalog.max((SELECT a.n FROM accounts a WHERE a.id = o.account_id) + i.account_id)::text
      || (SELECT b.n FROM accounts b WHERE b.id = o.account_id)::text
  FROM orders i WHERE false
)
FROM orders o;
