SELECT q.label
FROM (SELECT name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label = (SELECT status FROM orders WHERE id = $2);

SELECT q.label
FROM (SELECT name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label IN (SELECT status FROM orders WHERE id = $2);

SELECT q.label
FROM (SELECT name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label IN (SELECT status FROM orders WHERE account_id = $2 LIMIT 1);

SELECT q.label
FROM (SELECT name AS label FROM accounts WHERE id = $1) q
WHERE q.label IN (SELECT status FROM orders WHERE id = $2);

SELECT q.label
FROM (SELECT id, name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label IN (SELECT o.status FROM orders o WHERE o.id = q.id);

SELECT q.label
FROM (SELECT email, name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label IN (SELECT status FROM orders WHERE id = email);

SELECT q.label
FROM (SELECT NULL::text AS label FROM accounts WHERE id = $1) q
WHERE q.label IN (SELECT status FROM orders);

SELECT q.label
FROM (SELECT id, name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id = q.id)::text[]);
