-- 0: Quiet — keyed correlation over a computed derived column (direct).
SELECT q.label
FROM (SELECT id, name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id = q.id)::text[]);

-- 1: Quiet — keyed correlation over a computed derived column (expression).
SELECT q.id
FROM (SELECT id, name || '' AS label FROM accounts WHERE id = $1) q
WHERE lower(q.label) = ANY((SELECT o.status FROM orders o WHERE o.id = q.id)::text[]);

-- 2: Reported (orders) — non-key correlation over a computed derived column (expression, #9232).
SELECT q.id
FROM (SELECT id, name || '' AS label FROM accounts WHERE id = $1) q
WHERE lower(q.label) = ANY((SELECT o.status FROM orders o WHERE o.id <> q.id)::text[]);

-- 3: Reported (orders) — non-key correlation over a computed derived column (direct).
SELECT q.label
FROM (SELECT id, name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id <> q.id)::text[]);

-- 4: Quiet — keyed read through an unaliased view.
SELECT q.id
FROM (SELECT id, name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT status FROM order_view WHERE id = q.id)::text[]);

-- 5: Quiet — keyed read through an unaliased view qualified by view name.
SELECT q.id
FROM (SELECT id, name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT status FROM order_view WHERE order_view.id = q.id)::text[]);

-- 6: Quiet — keyed table joined with an unaliased view.
SELECT q.id
FROM (SELECT id, name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o JOIN order_view ON order_view.id = o.id WHERE o.id = q.id)::text[]);

-- 7: Quiet — keyed read through an aliased view.
SELECT q.id
FROM (SELECT id, name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT v.status FROM order_view v WHERE v.id = q.id)::text[]);

-- 8: Reported (order_view) — non-key correlation through an unaliased view.
SELECT q.id
FROM (SELECT id, name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT status FROM order_view WHERE id <> q.id)::text[]);

-- 9: Quiet — scalar subquery keyed read through an unaliased view.
SELECT q.id
FROM (SELECT id, name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label = (SELECT status FROM order_view WHERE id = q.id);

-- 10: Quiet — keyed correlation over a plain derived column.
SELECT q.id
FROM (SELECT id, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id = q.id)::text[]);

-- 11: Reported (orders) — non-key correlation over a plain derived column.
SELECT q.id
FROM (SELECT id, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id <> q.id)::text[]);

-- 12: Quiet — keyed correlation over a CTE plain column.
WITH q AS (SELECT id, name AS label FROM accounts WHERE id = $1)
SELECT q.id
FROM q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id = q.id)::text[]);

-- 13: Quiet — keyed correlation over a SELECT * derived table.
SELECT q.id
FROM (SELECT * FROM accounts WHERE id = $1) q
WHERE q.name = ANY((SELECT o.status FROM orders o WHERE o.id = q.id)::text[]);

-- 14: Quiet — lower(q.label) over a plain derived column.
SELECT q.id
FROM (SELECT id, name AS label FROM accounts WHERE id = $1) q
WHERE lower(q.label) = ANY((SELECT o.status FROM orders o WHERE o.id = q.id)::text[]);

-- 15: Quiet — joined base table beside a plain derived table, correlated to base table.
SELECT a.id
FROM accounts a
JOIN (SELECT id, name AS label FROM accounts WHERE id = $1) q ON a.id = q.id
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id = a.id)::text[]);

-- 16: Quiet — plain derived column with an aliased inner view.
SELECT q.id
FROM (SELECT id, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT v.status FROM order_view v WHERE v.id = q.id)::text[]);

-- 17: Quiet — keyed correlation over a bounded base table.
SELECT a.id
FROM accounts a
WHERE a.id = $1
  AND a.name = ANY((SELECT o.status FROM orders o WHERE o.id = a.id)::text[]);

-- 18: Reported (orders) — non-key correlation over a bounded base table.
SELECT a.id
FROM accounts a
WHERE a.id = $1
  AND a.name = ANY((SELECT o.status FROM orders o WHERE o.account_id = a.id)::text[]);

-- 19: Reported (accounts) — unbounded outer base table stays reported (ReadQuery never bounds outer table).
SELECT a.id
FROM accounts a
WHERE a.id = ANY((SELECT o.account_id FROM orders o WHERE o.id = a.id)::uuid[]);
