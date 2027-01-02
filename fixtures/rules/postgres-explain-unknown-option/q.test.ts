import { query } from "@example/db";
query("EXPLAIN (ANALYSE, RANGE_TABLE) SELECT id FROM posts");
query("EXPLAIN (ANALYSE false) SELECT id FROM posts");
