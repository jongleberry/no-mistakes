import { query } from "@example/db";

query('SELECT v.key FROM case_records v WHERE v."Key" = $1');
query("SELECT v.key FROM case_records v WHERE v.KEY = $1");
query('SELECT v.key FROM case_records v WHERE v.key = $1 AND v."Key" = $2');
query("SELECT p.tenant_id FROM partition_items p CROSS JOIN pg_catalog.pg_class c WHERE relallfrozen = $1");
query("SELECT p.tenant_id FROM partition_items p CROSS JOIN pg_catalog.pg_class c WHERE relallfrozen = $1 AND p.tenant_id = $2");
