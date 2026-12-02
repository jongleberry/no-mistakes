SELECT COALESCE(
  pg_catalog.sum(pg_catalog.sum(
    (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
  )) OVER (),
  0
)
FROM orders o;
