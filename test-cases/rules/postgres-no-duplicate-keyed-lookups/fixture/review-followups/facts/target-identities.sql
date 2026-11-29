SELECT (SELECT n FROM accounts a ORDER BY n), (SELECT a.n FROM accounts a ORDER BY a.n);
SELECT (SELECT n AS score FROM accounts a ORDER BY score),
       (SELECT n AS score FROM accounts a ORDER BY a.score);
SELECT (SELECT pg_catalog.count(*) FROM accounts a GROUP BY n),
       (SELECT pg_catalog.count(*) FROM accounts a GROUP BY a.n);
SELECT (SELECT E'same'), (SELECT 'same');
SELECT (SELECT INTEGER '1'), (SELECT CAST('1' AS INTEGER));
