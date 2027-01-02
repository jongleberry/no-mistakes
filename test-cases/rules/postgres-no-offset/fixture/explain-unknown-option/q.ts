import { query } from "@example/db";
query("EXPLAIN (ANALYZE, RANGE_TABLE) SELECT id FROM posts OFFSET 1");
query("EXPLAIN (ANALYSE, RANGE_TABLE) SELECT id FROM posts OFFSET 1");
query("EXPLAIN (ANALYSE false) SELECT id FROM posts OFFSET 1");
