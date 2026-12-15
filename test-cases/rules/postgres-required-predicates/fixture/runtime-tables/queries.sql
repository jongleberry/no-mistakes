SELECT id FROM public.events_202601 WHERE tenant_id = 1;
SELECT e.id FROM public.events_202601 AS e(id, owner) WHERE e.owner = 1;
SELECT e.id FROM public.events_202601 e JOIN public.accounts a ON e.id = a.account_id WHERE tenant_id = 1;
SELECT id FROM public.events_202601;
SELECT e.id FROM public.events_archive AS e(id, owner) WHERE e.owner = 1;
