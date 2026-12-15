SELECT e.id FROM public.events AS e(id, owner) WHERE e.owner IN (SELECT owner FROM public.accounts);
SELECT e.id FROM public.events AS e(id, owner) WHERE e.owner IN (SELECT a.account_id FROM public.accounts AS a);
