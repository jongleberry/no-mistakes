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
