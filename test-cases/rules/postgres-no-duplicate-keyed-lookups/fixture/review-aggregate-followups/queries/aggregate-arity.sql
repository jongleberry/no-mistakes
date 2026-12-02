SELECT CASE WHEN o.enabled
  THEN sum((SELECT a.n FROM accounts a WHERE a.id = o.account_id), 0)
  ELSE (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
END FROM orders o;

SELECT CASE WHEN o.enabled
  THEN sum((SELECT a.n FROM accounts a WHERE a.id = o.account_id))
  ELSE (SELECT b.n FROM accounts b WHERE b.id = o.account_id)
END FROM orders o GROUP BY o.enabled, o.account_id;
