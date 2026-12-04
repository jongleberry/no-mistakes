import { query } from "@example/db";

query('SELECT v."Key" FROM typed_records v WHERE v."Key"::text = $1 LIMIT 1');
query("SELECT t.key FROM items t CROSS JOIN typed_records v WHERE key = $1 AND token::text = $2");
query("SELECT t.key FROM items t CROSS JOIN pg_inherits i WHERE key = $1");
query("SELECT t.key FROM items t CROSS JOIN pg_class c WHERE key = $1 AND relname::text = $2");
query("SELECT i.inhrelid FROM pg_catalog.pg_inherits i WHERE i.inhparent::text = $1 LIMIT 1");
query("SELECT token FROM partially_typed_records WHERE token::text = $1 LIMIT 1");
query('SELECT t.token FROM items t JOIN typed_records v ON v."Key" = COALESCE(t.token, t.token) WHERE t.key = $1 LIMIT 1');
query("SELECT t.token FROM items t JOIN direct_records v ON v.token = COALESCE(t.token, t.token) WHERE t.key = $1 LIMIT 1");
