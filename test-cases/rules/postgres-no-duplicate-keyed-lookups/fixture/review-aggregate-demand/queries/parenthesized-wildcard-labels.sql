SELECT (
  SELECT (
    SELECT count(o.*) FILTER (WHERE EXISTS (SELECT (o.*) ORDER BY x))
    FROM (VALUES (2)) z(x)
  )
  + (SELECT a.n FROM accounts a WHERE a.id = p.account_id)
  + (SELECT b.n FROM accounts b WHERE b.id = p.account_id)
  FROM (VALUES (1)) o(x) WHERE FALSE
)
FROM orders p;

SELECT (
  SELECT (
    SELECT count(o.*) FILTER (WHERE EXISTS (SELECT (o.*) AS ignored ORDER BY x))
    FROM (VALUES (2)) z(x)
  )
  + (SELECT a.n FROM accounts a WHERE a.id = p.account_id)
  + (SELECT b.n FROM accounts b WHERE b.id = p.account_id)
  FROM (VALUES (1)) o(x) WHERE FALSE
)
FROM orders p;

SELECT (
  SELECT (
    SELECT count(o.*) FILTER (WHERE EXISTS (SELECT (o.*) AS ignored ORDER BY x + 0))
    FROM (VALUES (2)) z(x)
  )
  + (SELECT a.n FROM accounts a WHERE a.id = p.account_id)
  + (SELECT b.n FROM accounts b WHERE b.id = p.account_id)
  FROM (VALUES (1)) o(x) WHERE FALSE
)
FROM orders p;

SELECT (
  SELECT (
    SELECT count(o.*) FILTER (WHERE EXISTS (SELECT (o.*) ORDER BY x + 0))
    FROM (VALUES (2)) z(x)
  )
  + (SELECT a.n FROM accounts a WHERE a.id = p.account_id)
  + (SELECT b.n FROM accounts b WHERE b.id = p.account_id)
  FROM (VALUES (1)) o(x) WHERE FALSE
)
FROM orders p;

SELECT (
  SELECT (
    SELECT count(o.*) FILTER (WHERE EXISTS (SELECT (SELECT o.*) ORDER BY x))
    FROM (VALUES (2)) z(x)
  )
  + (SELECT a.n FROM accounts a WHERE a.id = p.account_id)
  + (SELECT b.n FROM accounts b WHERE b.id = p.account_id)
  FROM (VALUES (1)) o(x) WHERE FALSE
)
FROM orders p;

SELECT (
  SELECT (
    SELECT count(o.*) FILTER (WHERE EXISTS (SELECT (SELECT o.*) ORDER BY x + 0))
    FROM (VALUES (2)) z(x)
  )
  + (SELECT a.n FROM accounts a WHERE a.id = p.account_id)
  + (SELECT b.n FROM accounts b WHERE b.id = p.account_id)
  FROM (VALUES (1)) o(x) WHERE FALSE
)
FROM orders p;

SELECT (
  SELECT coalesce((SELECT pg_catalog.sum(n) FROM (VALUES (1)) AS n(x) LIMIT 1), 0)
  + (SELECT a.n FROM accounts a WHERE a.id = p.account_id)
  + (SELECT b.n FROM accounts b WHERE b.id = p.account_id)
  FROM (VALUES (2)) AS o(n) WHERE FALSE
)
FROM orders p;

SELECT (
  SELECT coalesce((SELECT pg_catalog.sum(n) FROM (VALUES (1)) AS n(n) LIMIT 1), 0)
  + (SELECT a.n FROM accounts a WHERE a.id = p.account_id)
  + (SELECT b.n FROM accounts b WHERE b.id = p.account_id)
  FROM (VALUES (2)) AS o(n) WHERE FALSE
)
FROM orders p;

SELECT (
  SELECT (SELECT count(o.*) FILTER (WHERE pg_catalog.make_interval(years => 0) IS NOT NULL)
          FROM (VALUES (2)) z(years))
  + (SELECT a.n FROM accounts a WHERE a.id = p.account_id)
  + (SELECT b.n FROM accounts b WHERE b.id = p.account_id)
  FROM (VALUES (1)) o(x) WHERE FALSE
)
FROM orders p;

SELECT (
  SELECT (SELECT count(o.*) FILTER (WHERE pg_catalog.make_interval(years => z.years) IS NOT NULL)
          FROM (VALUES (2)) z(years))
  + (SELECT a.n FROM accounts a WHERE a.id = p.account_id)
  + (SELECT b.n FROM accounts b WHERE b.id = p.account_id)
  FROM (VALUES (1)) o(x) WHERE FALSE
)
FROM orders p;

SELECT (
  SELECT (SELECT count(o.*) FILTER (WHERE z > 0) FROM (VALUES (2)) z(x))
  + (SELECT a.n FROM accounts a WHERE a.id = p.account_id)
  + (SELECT b.n FROM accounts b WHERE b.id = p.account_id)
  FROM (VALUES (1)) o(z) WHERE FALSE
)
FROM orders p;

SELECT (
  SELECT (SELECT count(o.*) FILTER (WHERE z > 0) FROM (VALUES (2)) z(z))
  + (SELECT a.n FROM accounts a WHERE a.id = p.account_id)
  + (SELECT b.n FROM accounts b WHERE b.id = p.account_id)
  FROM (VALUES (1)) o(z) WHERE FALSE
)
FROM orders p;
