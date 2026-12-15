BEGIN;
DROP TABLE base;
CREATE TABLE IF NOT EXISTS base (active integer, other boolean);
SELECT COUNT(active) FROM base;
SELECT COUNT(other) FROM base;
ROLLBACK;
