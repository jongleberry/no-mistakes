SELECT q.result FROM public.accounts CROSS JOIN LATERAL (
  SELECT 1 AS result
  FROM (public.accounts JOIN other.accounts ON other.accounts.id = 1) AS j
  WHERE public.accounts.id = 1
) q WHERE public.accounts.id = 1;

SELECT 1 FROM (public.accounts JOIN other.accounts
  ON other.accounts.id = 1 AND public.accounts.id = 1) AS j;
