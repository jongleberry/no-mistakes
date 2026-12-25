-- Quiet: keyed correlation over a computed derived column (direct).
SELECT q.label
FROM (SELECT id, name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id = q.id)::text[]);

-- Quiet: keyed correlation over a computed derived column (expression).
SELECT q.id
FROM (SELECT id, name || '' AS label FROM accounts WHERE id = $1) q
WHERE lower(q.label) = ANY((SELECT o.status FROM orders o WHERE o.id = q.id)::text[]);

-- Reported: non-key correlation over a computed derived column (expression, issue #9232).
SELECT q.id
FROM (SELECT id, name || '' AS label FROM accounts WHERE id = $1) q
WHERE lower(q.label) = ANY((SELECT o.status FROM orders o WHERE o.id <> q.id)::text[]);

-- Reported: non-key correlation over a computed derived column (direct).
SELECT q.label
FROM (SELECT id, name || '' AS label FROM accounts WHERE id = $1) q
WHERE q.label = ANY((SELECT o.status FROM orders o WHERE o.id <> q.id)::text[]);

-- Quiet: keyed correlation over a bounded base table.
SELECT a.id
FROM accounts a
WHERE a.id = $1
  AND a.name = ANY((SELECT o.status FROM orders o WHERE o.id = a.id)::text[]);

-- Reported: non-key correlation over a bounded base table.
SELECT a.id
FROM accounts a
WHERE a.id = $1
  AND a.name = ANY((SELECT o.status FROM orders o WHERE o.account_id = a.id)::text[]);

-- Reported: unbounded outer base table stays reported (ReadQuery never bounds outer table),
-- while the keyed inner lookup stays quiet.
SELECT a.id
FROM accounts a
WHERE a.id = ANY((SELECT o.account_id FROM orders o WHERE o.id = a.id)::uuid[]);
