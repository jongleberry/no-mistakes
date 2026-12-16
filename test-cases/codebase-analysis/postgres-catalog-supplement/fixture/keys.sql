SET search_path = pg_catalog, public;
SELECT id FROM accounts WHERE public.accounts.id = $1;
SELECT id FROM accounts AS accounts WHERE public.accounts.id = $1;
SELECT 1 FROM (accounts a CROSS JOIN (SELECT 1 AS marker) s) AS a WHERE a.id = 1;
SELECT 1 FROM (accounts a CROSS JOIN (SELECT 1 AS marker) s) AS j WHERE j.id = 1;
SELECT 1 FROM (accounts a CROSS JOIN (SELECT 1 AS marker) s) AS j(parent, id) WHERE j.id = 1;
SELECT 1 FROM (accounts a CROSS JOIN (SELECT 1 AS id) s) AS j WHERE j.id = 1;
SELECT 1 FROM (accounts a FULL JOIN (SELECT 1 AS id) s USING (id)) AS j WHERE j.id = 1;
DELETE FROM codes WHERE public.codes.code = 'abc';
SELECT 1 FROM (codes c CROSS JOIN (SELECT 1 AS marker) s) AS j WHERE j.code = 'abc';
SELECT q.marker FROM public.pg_namespace CROSS JOIN LATERAL
  (SELECT 1 AS marker FROM pg_namespace WHERE public.pg_namespace.id = 1) q WHERE public.pg_namespace.id = 1;
SELECT 1 FROM accounts WHERE public.accounts.id = 7 AND parent = 3;
DELETE FROM codes WHERE public.codes.code = $1;
SELECT 1 FROM (codes c CROSS JOIN (SELECT 1 AS marker) s) AS j WHERE j.code = $1;
SELECT 1 FROM accounts WHERE public.accounts.id = 4294967296;
SET search_path = other, public;
SELECT q.id FROM public.accounts CROSS JOIN LATERAL
  (SELECT id FROM accounts WHERE public.accounts.id = $1) q WHERE public.accounts.id = 1;
CREATE TEMP TABLE accounts(id integer);
SELECT id FROM accounts WHERE public.accounts.id = $1;
