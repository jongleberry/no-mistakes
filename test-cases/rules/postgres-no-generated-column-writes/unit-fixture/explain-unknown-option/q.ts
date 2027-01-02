import { query } from "@example/db";
query("EXPLAIN (ANALYZE, RANGE_TABLE) INSERT INTO posts (id, body, slug) VALUES (1, 'a', 'a')");
query("EXPLAIN (ANALYSE, RANGE_TABLE) INSERT INTO posts (id, body, slug) VALUES (1, 'a', 'a')");
query("EXPLAIN (ANALYSE false) INSERT INTO posts (id, body, slug) VALUES (1, 'a', 'a')");
query("EXPLAIN (ANALYZE, RANGE_TABLE) SELECT 1");
