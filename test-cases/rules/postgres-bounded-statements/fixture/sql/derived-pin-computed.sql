SELECT q.label
FROM (SELECT name AS label FROM accounts WHERE id = $1) q
WHERE q.label IN (SELECT status FROM orders);

SELECT q.label
FROM (SELECT name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label IN (SELECT status FROM orders);
