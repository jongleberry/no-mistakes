SELECT a.id
FROM accounts a
WHERE a.id = ANY(ARRAY(
  SELECT q.id::uuid
  FROM (
    SELECT o.id, a2.id
    FROM orders o
    JOIN accounts a2 ON a2.id = o.account_id
    WHERE o.id = $1
  ) q
));

SELECT a.id
FROM accounts a
WHERE a.id = ANY(ARRAY(
  SELECT q.account_id::uuid
  FROM (SELECT o.account_id FROM orders o) q
));
