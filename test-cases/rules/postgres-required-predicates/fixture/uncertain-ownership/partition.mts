import { query } from "@example/db";

query("SELECT p.tenant_id FROM partition_items p CROSS JOIN pg_catalog.pg_class c CROSS JOIN later_items l WHERE relallfrozen = $1");
query("SELECT p.tenant_id FROM partition_items p CROSS JOIN pg_catalog.pg_class c CROSS JOIN later_items l WHERE relallfrozen = $1 AND l.item_id = $2");
