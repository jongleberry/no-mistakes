SELECT (SELECT sum(outer_n) FROM (VALUES (1)) AS i(inner_n))
FROM (VALUES (2)) AS o(outer_n);

SELECT (SELECT sum(o.outer_n) FROM (VALUES (1)) AS i(inner_n))
FROM (VALUES (2)) AS o(outer_n);

SELECT (SELECT sum(inner_n) FROM (VALUES (1)) AS i(inner_n))
FROM (VALUES (2)) AS o(outer_n);

SELECT (SELECT count(i) FROM (VALUES (1)) AS i(inner_n))
FROM (VALUES (2)) AS o(outer_n);

SELECT (SELECT sum(relpages) FROM pg_catalog.pg_class AS i)
FROM (VALUES (2)) AS o(outer_n);

SELECT (SELECT sum(o.outer_n) FILTER (WHERE (SELECT inner_n > 0))
        FROM (VALUES (1)) AS i(inner_n))
FROM (VALUES (2)) AS o(outer_n);

SELECT (SELECT sum(o.outer_n) FILTER (WHERE (SELECT i.inner_n > 0))
        FROM (VALUES (1)) AS i(inner_n))
FROM (VALUES (2)) AS o(outer_n);

SELECT (SELECT sum(o.outer_n) FILTER (
          WHERE (SELECT inner_n > 0 FROM (VALUES (1)) AS shadow(inner_n)))
        FROM (VALUES (1)) AS i(inner_n))
FROM (VALUES (2)) AS o(outer_n);

SELECT (SELECT sum((SELECT outer_n)) FROM (VALUES (1)) AS i(inner_n))
FROM (VALUES (2)) AS o(outer_n);

SELECT (SELECT sum((SELECT o.outer_n)) FROM (VALUES (1)) AS i(inner_n))
FROM (VALUES (2)) AS o(outer_n);

SELECT (SELECT sum((SELECT inner_n)) FROM (VALUES (1)) AS i(inner_n))
FROM (VALUES (2)) AS o(outer_n);

SELECT (SELECT sum((SELECT inner_n FROM (VALUES (2)) AS s(inner_n)))
        FROM (VALUES (1)) AS i(inner_n))
FROM (VALUES (2)) AS o(outer_n);

SELECT (SELECT count((SELECT 1 AS inner_n ORDER BY inner_n))
        FROM (VALUES (1)) AS i(inner_n))
FROM (VALUES (2)) AS o(outer_n);

SELECT (SELECT count((SELECT 1 AS inner_n GROUP BY inner_n))
        FROM (VALUES (1)) AS i(inner_n))
FROM (VALUES (2)) AS o(outer_n);

SELECT (SELECT count((SELECT DISTINCT ON (inner_n) 1 AS inner_n))
        FROM (VALUES (1)) AS i(inner_n))
FROM (VALUES (2)) AS o(outer_n);

SELECT (
  SELECT sum((SELECT 1 ORDER BY outer_n))
  FROM (VALUES (1)) AS i(inner_n)
)
FROM (VALUES (2)) AS o(outer_n);
SELECT (
  SELECT sum((SELECT 1 AS outer_n ORDER BY outer_n))
  FROM (VALUES (1)) AS i(inner_n)
)
FROM (VALUES (2), (3)) AS o(outer_n);
