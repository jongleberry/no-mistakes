SET search_path = pg_catalog, public;
SELECT id FROM accounts WHERE public.accounts.id = $1;
SELECT id FROM accounts AS accounts WHERE public.accounts.id = $1;
SELECT 1 FROM (accounts a CROSS JOIN (SELECT 1 AS marker) s) AS a WHERE a.id = 1;
SELECT 1 FROM (accounts a CROSS JOIN (SELECT 1 AS marker) s) AS j WHERE j.id = 1;
SELECT 1 FROM (accounts a CROSS JOIN (SELECT 1 AS marker) s) AS j(parent, id) WHERE j.id = 1;
SELECT 1 FROM (accounts a CROSS JOIN (SELECT 1 AS id) s) AS j WHERE j.id = 1;
SELECT 1 FROM (accounts a FULL JOIN (SELECT 1 AS id) s USING (id)) AS j WHERE j.id = 1;
SET search_path = other, public;
SELECT q.id FROM public.accounts CROSS JOIN LATERAL
  (SELECT id FROM accounts WHERE public.accounts.id = $1) q WHERE public.accounts.id = 1;
CREATE TEMP TABLE accounts(id integer);
SELECT id FROM accounts WHERE public.accounts.id = $1;
