import { query } from "@example/db";

query("SELECT t.relallfrozen FROM items t CROSS JOIN pg_catalog.pg_class c WHERE relallfrozen = $1");
query("SELECT t.relallfrozen FROM items t CROSS JOIN pg_catalog.pg_class c WHERE t.relallfrozen = $1");
query("SELECT v.relallfrozen FROM legacy_records v CROSS JOIN pg_catalog.pg_class c WHERE relallfrozen = $1");
query("SELECT v.relallfrozen FROM legacy_records v CROSS JOIN pg_catalog.pg_class c WHERE v.relallfrozen = $1");
query("SELECT v.key FROM bare_records v CROSS JOIN quoted_items t WHERE key = $1");
