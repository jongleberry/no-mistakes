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
WHERE a.id = ANY((SELECT o.account_ids FROM orders o WHERE o.id = a.id)::uuid[]);

-- 20: Reported (orders) — mixed qualified and bare outer non-pin read over a plain derived column.
SELECT q.id
FROM (SELECT id, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id <> q.id AND o.status <> label)::text[]);

-- 21: Reported (orders) — mixed qualified and bare outer non-pin read over a CTE plain column.
WITH q AS (SELECT id, name AS label FROM accounts WHERE id = $1)
SELECT q.id
FROM q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id <> q.id AND o.status <> label)::text[]);

-- 22: Quiet — keyed qualified correlation alongside a bare outer non-pin read.
SELECT q.id
FROM (SELECT id, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id = q.id AND o.status <> label)::text[]);

-- 23: Quiet — keyed bare outer read alongside a qualified outer read stays unjudged.
SELECT q.id
FROM (SELECT id AS outer_key, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id = outer_key AND o.status <> q.label)::text[]);

-- 24: Quiet — nested derived subquery with a keyed bare outer read stays unjudged.
SELECT q.id
FROM (SELECT id AS outer_key, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT t.status FROM (SELECT o.status FROM orders o WHERE o.id = outer_key AND o.status <> q.label) t)::text[]);

-- 25: Quiet — LATERAL subquery reading an unaliased view keyed to the preceding driver.
SELECT a.id
FROM accounts a
CROSS JOIN LATERAL (SELECT status FROM order_view WHERE id = a.id) x
WHERE a.id = $1;

-- 26: Reported (order_view) — LATERAL subquery reading an unaliased view without a key predicate.
SELECT a.id
FROM accounts a
CROSS JOIN LATERAL (SELECT status FROM order_view WHERE id <> a.id) x
WHERE a.id = $1;

-- 27: Reported (orders, accounts) — LATERAL subquery over an unaliased view with a bare outer read stays conservative.
SELECT a.id
FROM accounts a
JOIN orders o ON true
CROSS JOIN LATERAL (SELECT id FROM order_view WHERE id = a.id AND email = $2 LIMIT 1) x
JOIN accounts a2 ON a2.id = x.id
WHERE a.id = $1;

-- 28: Reported (orders) — bare outer non-key `=` over a plain derived column.
SELECT q.id
FROM (SELECT id, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id <> q.id AND o.status = label)::text[]);

-- 29: Reported (orders) — bare outer non-key `>` over a plain derived column.
SELECT q.id
FROM (SELECT id, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id <> q.id AND o.status > label)::text[]);

-- 30: Reported (orders) — bare outer non-key `<> lower(label)` over a plain derived column.
SELECT q.id
FROM (SELECT id, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id <> q.id AND o.status <> lower(label))::text[]);

-- 31: Reported (accounts, orders) — joined subquery with bare outer non-key `<>`.
SELECT q.id
FROM (SELECT id, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o JOIN accounts b ON b.id = o.account_id WHERE o.id <> q.id AND o.status <> label)::text[]);

-- 32: Reported (order_view) — unaliased view with bare outer non-key `=`.
SELECT q.id
FROM (SELECT id, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT status FROM order_view WHERE id <> q.id AND status = label)::text[]);

-- 33: Quiet — keyed bare outer `IN` read alongside a qualified outer read.
SELECT q.id
FROM (SELECT id AS outer_key, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id IN (outer_key, $2) AND o.status <> q.label)::text[]);

-- 34: Quiet — keyed bare outer `IS NOT DISTINCT FROM` read alongside a qualified outer read.
SELECT q.id
FROM (SELECT id AS outer_key, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id IS NOT DISTINCT FROM outer_key AND o.status <> q.label)::text[]);

-- 35: Quiet — unaliased view keyed by a bare outer `=` read alongside a qualified outer read.
SELECT q.id
FROM (SELECT id AS outer_key, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT status FROM order_view WHERE id = outer_key AND status <> q.label)::text[]);

-- 36: Quiet — joined subquery keyed by a bare outer `=` read alongside a qualified outer read.
SELECT q.id
FROM (SELECT id AS outer_key, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o JOIN accounts b ON b.id = o.account_id WHERE o.id = outer_key AND o.status <> q.label)::text[]);

-- 37: Reported (orders) — joined subquery where only the second table is keyed by a bare outer read.
SELECT q.id
FROM (SELECT id, email AS outer_email, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o JOIN accounts b ON b.id = o.account_id WHERE email = outer_email AND o.status <> q.label)::text[]);

-- 38: Reported (orders) — bare outer read against a non-key expression on a table column.
SELECT q.id
FROM (SELECT id, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id <> q.id AND lower(o.status) = label)::text[]);

-- 39: Reported (order_view) — bare outer read against a non-key expression on an unaliased view.
SELECT q.id
FROM (SELECT id, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT status FROM order_view WHERE id <> q.id AND lower(status) = label)::text[]);

-- 40: Reported (orders) — nested IN subquery keyed on outer email only filters non-key orders.account_id.
SELECT q.id
FROM (SELECT id, email AS outer_email, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.account_id IN (SELECT a2.id FROM accounts a2 WHERE a2.email = outer_email) AND o.status <> q.label)::text[]);

-- 41: Quiet — joined subquery where orders.id matches accounts.id and accounts.email is keyed by bare outer read.
SELECT q.id
FROM (SELECT id, email AS outer_email, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o JOIN accounts b ON b.id = o.id WHERE email = outer_email AND o.status <> q.label)::text[]);

-- 42: Quiet — nested IN subquery keyed by bare outer email fixes orders.id.
SELECT q.id
FROM (SELECT id, email AS outer_email, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id IN (SELECT a2.id FROM accounts a2 WHERE a2.email = outer_email) AND o.status <> q.label)::text[]);

-- 43: Quiet — derived table filtered outside by a keyed bare outer read.
SELECT q.id
FROM (SELECT id AS outer_key, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT t.status FROM (SELECT id, status FROM orders) t WHERE t.id = outer_key AND t.status <> q.label)::text[]);

-- 44: Reported (orders) — derived table filtered outside by a non-key bare outer read.
SELECT q.id
FROM (SELECT id, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT t.status FROM (SELECT id, status FROM orders) t WHERE t.status = label AND t.id <> q.id)::text[]);

-- 45: Quiet — CTE filtered outside by a keyed bare outer read.
SELECT q.id
FROM (SELECT id AS outer_key, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((WITH t AS (SELECT id, status FROM orders) SELECT t.status FROM t WHERE t.id = outer_key AND t.status <> q.label)::text[]);

-- 46: Reported (orders) — CTE filtered outside by a non-key bare outer read.
SELECT q.id
FROM (SELECT id, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((WITH t AS (SELECT id, status FROM orders) SELECT t.status FROM t WHERE t.status = label AND t.id <> q.id)::text[]);

-- 47: Reported (memberships) — partial composite key with bare outer read.
SELECT q.id
FROM (SELECT id AS outer_key, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT m.role FROM memberships m WHERE m.org_id = outer_key AND m.role <> q.label)::text[]);

-- 48: Quiet — full composite key with bare outer read.
SELECT q.id
FROM (SELECT id AS outer_key, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT m.role FROM memberships m WHERE m.org_id = outer_key AND m.user_id = $2 AND m.role <> q.label)::text[]);

-- 49: Reported (membership_view) — partial composite key on view with bare outer read.
SELECT q.id
FROM (SELECT id AS outer_key, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT role FROM membership_view WHERE org_id = outer_key AND role <> q.label)::text[]);

-- 50: Quiet — full composite key on view with bare outer read.
SELECT q.id
FROM (SELECT id AS outer_key, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT role FROM membership_view WHERE org_id = outer_key AND user_id = $2 AND role <> q.label)::text[]);

-- 51: Reported (orders) — unbalanced OR branch with bare outer read.
SELECT q.id
FROM (SELECT id AS outer_key, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id = outer_key OR o.status <> q.label)::text[]);

-- 52: Quiet — balanced OR branches fixing unique key with bare outer read.
SELECT q.id
FROM (SELECT id AS outer_key, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE (o.id = outer_key OR o.id = $2) AND o.status <> q.label)::text[]);

-- 53: Reported (order_view) — unbalanced OR branch on view with bare outer read.
SELECT q.id
FROM (SELECT id AS outer_key, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT status FROM order_view WHERE id = outer_key OR status <> q.label)::text[]);

-- 54: Quiet — balanced OR branches on derived table with bare outer read.
SELECT q.id
FROM (SELECT id AS outer_key, name AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT t.status FROM (SELECT id, status FROM orders) t WHERE (t.id = outer_key OR t.id = $2) AND t.status <> q.label)::text[]);
