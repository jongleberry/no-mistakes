import { query } from "@example/db";
query("EXPLAIN ANALYSE DELETE FROM posts");
query("EXPLAIN (ANALYSE) DELETE FROM posts");
query("EXPLAIN (ANALYSE false) DELETE FROM posts");
query("EXPLAIN (ANALYSE, RANGE_TABLE) DELETE FROM posts");
