import { query } from "@example/db";
query(`EXPLAIN (ANALYZE, RANGE_TABLE) INSERT INTO posts (payload) VALUES ('{"accountId": 1}')`);
query(`EXPLAIN (ANALYSE, RANGE_TABLE) INSERT INTO posts (payload) VALUES ('{"accountId": 1}')`);
query(`EXPLAIN (ANALYSE false) INSERT INTO posts (payload) VALUES ('{"accountId": 1}')`);
query("EXPLAIN (ANALYZE, RANGE_TABLE) SELECT 1");
