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
