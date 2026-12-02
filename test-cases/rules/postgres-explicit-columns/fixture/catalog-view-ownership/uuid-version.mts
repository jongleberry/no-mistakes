import { query } from "@example/db";

query("SELECT t.key FROM items t CROSS JOIN pg_catalog.pg_class c WHERE relallfrozen::text = $1 LIMIT 1");
query("SELECT c.relname FROM pg_catalog.pg_class c WHERE c.relallfrozen::text = $1 LIMIT 1");
