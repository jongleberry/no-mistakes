-- Both spellings execute without parentheses and with enabling options.
EXPLAIN ANALYZE SELECT p.id FROM posts p;
EXPLAIN ANALYSE SELECT p.id FROM posts p;
explain analyse select p.id from posts p;
ExPlAiN AnAlYsE VERBOSE SELECT p.id FROM posts p;
EXPLAIN (ANALYZE) SELECT p.id FROM posts p;
EXPLAIN (ANALYSE) SELECT p.id FROM posts p;
EXPLAIN (analyse) SELECT p.id FROM posts p;
EXPLAIN (ANALYZE true) SELECT p.id FROM posts p;
EXPLAIN (ANALYSE TRUE) SELECT p.id FROM posts p;
EXPLAIN (ANALYZE on) SELECT p.id FROM posts p;
EXPLAIN (analyse ON) SELECT p.id FROM posts p;
EXPLAIN (ANALYZE 1) SELECT p.id FROM posts p;
EXPLAIN (Analyse 1) SELECT p.id FROM posts p;
EXPLAIN (ANALYZE false, ANALYSE true) SELECT p.id FROM posts p;

-- Option lists that turn execution off do not run the query.
EXPLAIN (ANALYZE false) SELECT p.id FROM posts p;
EXPLAIN (ANALYSE false) SELECT p.id FROM posts p;
EXPLAIN (ANALYSE FALSE) SELECT p.id FROM posts p;
EXPLAIN (ANALYZE off) SELECT p.id FROM posts p;
EXPLAIN (analyse OFF) SELECT p.id FROM posts p;
EXPLAIN (ANALYZE 0) SELECT p.id FROM posts p;
EXPLAIN (Analyse 0) SELECT p.id FROM posts p;
EXPLAIN (FORMAT JSON, ANALYSE false) SELECT p.id FROM posts p;
EXPLAIN (ANALYSE true, ANALYZE false) SELECT p.id FROM posts p;

-- Strings and comments stay untouched and reported line numbers stay exact.
-- EXPLAIN ANALYSE SELECT p.id FROM posts p;
SELECT 'EXPLAIN ANALYSE SELECT p.id FROM posts p' AS literal_text;
EXPLAIN
/* EXPLAIN ANALYSE */
ANALYSE
SELECT 'EXPLAIN ANALYSE', p.id
FROM posts p;

-- Matched reads pass under both spellings.
EXPLAIN ANALYSE SELECT p.id FROM posts p JOIN eligibility e ON p.id = e.post_id;
EXPLAIN (ANALYSE) SELECT p.id FROM posts p JOIN eligibility e ON p.id = e.post_id;
