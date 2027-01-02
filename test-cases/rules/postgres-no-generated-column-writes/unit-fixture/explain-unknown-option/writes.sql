EXPLAIN (ANALYZE, RANGE_TABLE) INSERT INTO posts (id, body, slug) VALUES (1, 'a', 'a');
EXPLAIN (ANALYSE, RANGE_TABLE) INSERT INTO posts (id, body, slug) VALUES (1, 'a', 'a');
EXPLAIN (ANALYSE false) INSERT INTO posts (id, body, slug) VALUES (1, 'a', 'a');
