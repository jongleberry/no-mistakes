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
