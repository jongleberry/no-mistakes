SELECT q.result FROM public.accounts CROSS JOIN LATERAL (
  SELECT 1 AS result
  FROM (public.accounts JOIN other.accounts ON other.accounts.id = 1) AS j
  WHERE public.accounts.id = 1
) q WHERE public.accounts.id = 1;

SELECT 1 FROM (public.accounts JOIN other.accounts
  ON other.accounts.id = 1 AND public.accounts.id = 1) AS j;

DELETE FROM accounts a
USING (orders x CROSS JOIN (SELECT 1 AS marker) s) AS x
JOIN other.accounts c ON c.id = x.account_id,
((SELECT 1 AS account_id) x CROSS JOIN (SELECT 1 AS marker) s) AS y
WHERE a.id = c.id;

DELETE FROM accounts a
USING (orders x CROSS JOIN (SELECT 1 AS marker) s) AS x
JOIN other.accounts c ON c.id = 1,
((SELECT 1 AS account_id) x CROSS JOIN (SELECT 1 AS marker) s) AS y
WHERE a.id = c.id;
