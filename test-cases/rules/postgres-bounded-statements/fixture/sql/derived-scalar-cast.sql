SELECT a.id
FROM accounts a
WHERE a.id = ANY(ARRAY(
  SELECT q.account_id::uuid
  FROM (SELECT o.account_id FROM orders o WHERE o.id = $1) q
));

SELECT a.id
FROM accounts a
WHERE a.id = ANY(ARRAY(
  SELECT q.acc_id::uuid
  FROM (SELECT o.account_id AS acc_id FROM orders o WHERE o.id = $1) q
));

SELECT a.id
FROM accounts a
WHERE a.id = ANY(ARRAY(
  SELECT q.aid::uuid
  FROM (SELECT o.account_id FROM orders o WHERE o.id = $1) q(aid)
));

SELECT a.id
FROM accounts a
WHERE a.id = ANY(ARRAY(
  SELECT q2.account_id::uuid
  FROM (
    SELECT q1.account_id
    FROM (SELECT o.account_id FROM orders o WHERE o.id = $1) q1
  ) q2
));
