SELECT q.label
FROM (SELECT name AS label FROM accounts WHERE id = $1) q
WHERE q.label IN (SELECT status FROM orders);

SELECT q.label
FROM (SELECT name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label IN (SELECT status FROM orders);

SELECT q.id
FROM (SELECT a.* FROM accounts a JOIN orders o ON o.id = a.id WHERE a.id = $1) q
WHERE q.name IN (SELECT status FROM orders);

SELECT q.label
FROM (SELECT max(status) AS label, array_agg(status) AS statuses FROM orders) q
WHERE q.label = ANY(q.statuses);

SELECT q.label
FROM (SELECT name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY(SELECT status FROM orders);
