-- EXISTS discards its projection but still evaluates its reachable WHERE.
SELECT o.id FROM orders o
WHERE EXISTS (
  SELECT 1
  WHERE (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
      = (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
);
SELECT o.id FROM orders o
WHERE EXISTS (
  SELECT 1
  WHERE FALSE AND (SELECT a.n FROM accounts a WHERE a.id = o.account_id)
                = (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
);
