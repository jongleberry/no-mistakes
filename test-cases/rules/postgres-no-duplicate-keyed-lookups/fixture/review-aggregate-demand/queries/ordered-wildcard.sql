SELECT (SELECT pg_catalog.array_agg(o.* ORDER BY z.*) FROM accounts z),
       a.id, b.id
FROM orders o
LEFT JOIN accounts a ON a.id = o.account_id
LEFT JOIN accounts b ON b.id = o.account_id
WHERE FALSE;

SELECT
  (SELECT s.n FROM
    (SELECT pg_catalog.count(o.*) FILTER (WHERE o.id IS NOT NULL) AS n) s
    CROSS JOIN (VALUES (1)) o(id)),
  a.id, b.id
FROM orders o
LEFT JOIN accounts a ON a.id = o.account_id
LEFT JOIN accounts b ON b.id = o.account_id
WHERE FALSE
GROUP BY a.id, b.id;
