SELECT e.id FROM public.events_202601 AS e(id, owner) WHERE e.owner IN (SELECT owner FROM public.accounts);
SELECT e.id FROM public.events_202601 AS e(id, owner) WHERE e.owner IN (SELECT account_id FROM public.accounts);
SELECT e.id FROM public.events_202601 AS e(id, owner) WHERE e.owner IN (SELECT a.owner FROM public.accounts AS a(owner));
SELECT e.id FROM public.events_202601 AS e(id, owner) WHERE e.owner IN (SELECT owner FROM public.accounts AS a(owner));
SELECT e.id FROM public.events_202601 AS e(id, owner) WHERE e.owner IN (SELECT owner FROM public.accounts AS a(owner) TABLESAMPLE BERNOULLI (owner));
SELECT e.id FROM public.events_202601 AS e(id, owner) WHERE e.owner IN (SELECT owner FROM public.accounts AS a(owner) TABLESAMPLE BERNOULLI (10));
