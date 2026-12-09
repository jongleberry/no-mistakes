SELECT (WITH c(score) AS (VALUES (1)) TABLE c);
SELECT (WITH c(first, second) AS (VALUES (1, 2)) TABLE c);
SELECT (WITH c AS (SELECT * FROM unknown_table) TABLE c);
