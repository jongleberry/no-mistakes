EXPLAIN (ANALYZE, RANGE_TABLE) INSERT INTO posts (payload) VALUES ('{"accountId": 1}');
EXPLAIN (ANALYSE, RANGE_TABLE) INSERT INTO posts (payload) VALUES ('{"accountId": 1}');
EXPLAIN (ANALYSE false) INSERT INTO posts (payload) VALUES ('{"accountId": 1}');
