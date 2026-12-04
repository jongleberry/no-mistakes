SELECT p.tenant_id FROM partition_items p CROSS JOIN pg_catalog.pg_class c WHERE relallfrozen = 1;
SELECT p.tenant_id FROM partition_items p CROSS JOIN pg_catalog.pg_class c WHERE relallfrozen = 1 AND p.tenant_id = 2;
SELECT p.tenant_id FROM partition_items p CROSS JOIN pg_catalog.pg_class c WHERE p.relallfrozen = 1 AND p.tenant_id = 2;
