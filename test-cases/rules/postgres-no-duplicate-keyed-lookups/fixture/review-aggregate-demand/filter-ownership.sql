SELECT count(i.*) FILTER (WHERE i.x > 0),
       count(i.*) FILTER (WHERE (i.*) IS NOT NULL),
       count(i.*) FILTER (
         WHERE EXISTS (
           SELECT 1 FROM (VALUES (2)) AS i(x) WHERE i.x > 0
         )
       ),
       count(i.*) FILTER (WHERE true),
       count(i.*) FILTER (WHERE EXISTS (SELECT 1 FROM to_jsonb(i.*))),
       count(i.*) FILTER (WHERE EXISTS (
         SELECT 1 FROM (VALUES (2)) AS i(x) CROSS JOIN to_jsonb(i.*)
       )),
       count(i.*) FILTER (WHERE EXISTS (
         SELECT 1 FROM to_jsonb(i.*) CROSS JOIN (VALUES (2)) AS i(x)
       )),
       count(i.*) FILTER (WHERE x > 0),
       count(i.*) FILTER (WHERE EXISTS (
         SELECT 1 FROM (VALUES (2)) AS peer(x) WHERE x > 0
       )),
       count(i.*) FILTER (WHERE to_jsonb(i) IS NOT NULL),
       count(i.*) FILTER (WHERE EXISTS (
         SELECT 1 FROM (VALUES (2)) AS i(x) WHERE to_jsonb(i) IS NOT NULL
       )),
       count(i.*) FILTER (WHERE EXISTS (
         SELECT 1 FROM (VALUES (2)) AS peer(i) WHERE to_jsonb(i) IS NOT NULL
       )),
       count(i.*) FILTER (WHERE EXISTS (SELECT 1 AS x ORDER BY x)),
       count(i.*) FILTER (WHERE EXISTS (SELECT 1 AS x ORDER BY x + 0)),
       count(i.*) FILTER (WHERE EXISTS (SELECT 1 AS x WHERE x > 0 ORDER BY x)),
       count(i.*) FILTER (WHERE EXISTS (VALUES (1) ORDER BY column1)),
       count(i.*) FILTER (WHERE EXISTS (VALUES (column1) ORDER BY column1)),
       count(i.*) FILTER (WHERE EXISTS (SELECT DISTINCT ON (x) 1 AS x)),
       count(i.*) FILTER (WHERE EXISTS (SELECT DISTINCT ON (x + 0) 1 AS x)),
       count(i.*) FILTER (WHERE EXISTS (SELECT 1 AS x GROUP BY x)),
       count(i.*) FILTER (WHERE EXISTS (SELECT 1 AS x GROUP BY x + 0)),
       count(i.*) FILTER (WHERE EXISTS (SELECT x AS x GROUP BY x)),
       count(i.*) FILTER (WHERE EXISTS (
         SELECT 1 AS x FROM (VALUES (2)) AS p(x) GROUP BY x
       )),
       count(i.*) FILTER (WHERE EXISTS (
         SELECT 1 FROM (VALUES (2)) p(y)
         WHERE EXISTS (VALUES (p.*, 1) ORDER BY column2)
       )),
       count(i.*) FILTER (WHERE EXISTS (
         SELECT 1 FROM (VALUES (2)) p(y)
         WHERE EXISTS (VALUES (p.*) ORDER BY column2)
       )),
       count(i.*) FILTER (WHERE EXISTS (
         SELECT 1 FROM pg_catalog.pg_class c
         WHERE EXISTS (VALUES (c.*) ORDER BY column2)
       )),
       count(i.*) FILTER (WHERE EXISTS (
         SELECT 1 FROM pg_catalog.pg_class c WHERE relname <> ''
       )),
       count(i.*) FILTER (WHERE EXISTS (
         SELECT 1 FROM pg_catalog.pg_class c WHERE i.relname <> ''
       )),
       count(i.*) FILTER (WHERE (SELECT z.*) > 0),
       count(i.*) FILTER (WHERE (SELECT z.z_value) > 0),
       count(i.*) FILTER (WHERE (
         SELECT z.* FROM (VALUES (2)) AS z(z_value)
       ) > 0),
       count(i.*) FILTER (WHERE EXISTS (
         SELECT 1 FROM (SELECT (p.*) FROM (VALUES (1, 2)) p(a, x)) d(renamed)
         WHERE x > 0
       )),
       count(i.*) FILTER (WHERE EXISTS (
         SELECT 1 FROM (SELECT p.a FROM (VALUES (1, 2)) p(a, x)) d(renamed)
         WHERE x > 0
       )),
       count(i.*) FILTER (WHERE EXISTS (
         (SELECT 1 FROM (VALUES (2)) i(x)) ORDER BY i.x
       )),
       count(i.*) FILTER (WHERE EXISTS (
         (SELECT 1 FROM (VALUES (2)) p(x)) ORDER BY i.x
       ))
FROM (VALUES (1, 1, 1, 'x')) AS i(x, column1, column2, relname)
CROSS JOIN (VALUES (1)) AS z(z_value);
