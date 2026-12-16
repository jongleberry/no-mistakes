DELETE FROM records AS r USING unnest($1::text[]) AS u(tenant_id)
WHERE r.tenant_id = u.tenant_id;

DELETE FROM records AS r USING unnest($1::text[], $2::integer[]) AS u(tenant_id, id)
WHERE r.tenant_id = u.tenant_id AND r.id = u.id;

DELETE FROM records AS r USING unnest($1::text[]) AS u(tenant_id)
WHERE tenant_id = u.tenant_id;

DELETE FROM records AS r USING unnest($1::integer[]) AS u(id)
WHERE r.id = u.id;

DELETE FROM records AS r
USING source_rows AS sr, LATERAL unnest(ARRAY[sr.tenant_id]) AS u(tenant_id)
WHERE r.tenant_id = u.tenant_id;
