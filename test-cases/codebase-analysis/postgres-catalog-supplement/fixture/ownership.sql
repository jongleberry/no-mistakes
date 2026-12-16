SET search_path = pg_catalog, public;
SELECT q.tenant_id
FROM other.sales
CROSS JOIN LATERAL (
  SELECT tenant_id
  FROM public.sales
  WHERE tenant_id = 7
    AND other.sales.phase::text = 'paid'::text
) q
WHERE other.sales.id = 1;

SELECT q.tenant_id
FROM other.sales
CROSS JOIN LATERAL (
  SELECT tenant_id
  FROM public.sales
  WHERE tenant_id = 7
    AND public.sales.phase::text = 'paid'::text
) q
WHERE other.sales.id = 1;
