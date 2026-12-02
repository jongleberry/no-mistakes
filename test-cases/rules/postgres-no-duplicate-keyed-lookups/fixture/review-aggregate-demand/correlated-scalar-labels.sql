SELECT (SELECT i.*) FROM (VALUES (1)) i(score);
SELECT (SELECT i.* FROM (VALUES (2)) i(local_score)) FROM (VALUES (1)) i(score);
SELECT (SELECT i.* FROM view_ids i WHERE i.id = 1) FROM (VALUES (1)) i(score);
SELECT (SELECT (i.*) AS ignored) FROM (VALUES (1)) i(score);
SELECT (WITH RECURSIVE c(score) AS (VALUES (1)) SELECT c.* FROM c);
SELECT (
  WITH RECURSIVE earlier AS (SELECT later.* FROM later), later(score) AS (VALUES (1))
  SELECT earlier.* FROM earlier
);
SELECT (
  WITH RECURSIVE c(score) AS (VALUES (1) UNION ALL SELECT score + 1 FROM c WHERE score < 1)
  SELECT c.* FROM c
);
SELECT (
  SELECT i.*
  FROM XMLTABLE('/r' PASSING XMLPARSE(DOCUMENT '<r>1</r>') COLUMNS local_score int PATH '.') AS i
)
FROM (VALUES (1)) AS i(score);

SELECT (SELECT g.* FROM pg_catalog.generate_series(1, 1) AS g(score));
SELECT (SELECT * FROM pg_catalog.generate_series(1, 1) AS score);
SELECT (SELECT g.* FROM generate_series(1) AS g);
SELECT (SELECT g.* FROM pg_catalog.unnest(ARRAY[1]) AS g("Score"));

SELECT (
    SELECT d.*
    FROM (VALUES (1)) i(local_score) CROSS JOIN LATERAL (SELECT i.*) d
)
FROM (VALUES (2)) i(outer_score);

SELECT (
    SELECT d.*
    FROM LATERAL (SELECT i.*) d CROSS JOIN (VALUES (1)) i(later_score)
)
FROM (VALUES (2)) i(outer_score);

SELECT (
    SELECT d.*
    FROM (VALUES (1)) i(local_score) CROSS JOIN (SELECT i.*) d
)
FROM (VALUES (2)) i(outer_score);

SELECT (SELECT unnest.* FROM unnest(ARRAY[1]))
FROM (VALUES (2)) AS unnest(score);

SELECT (
    SELECT merged.*
    FROM (VALUES (1)) a("Score")
    JOIN (VALUES (1)) b("Score") USING ("Score") AS merged
)
FROM (VALUES (2)) AS merged(outer_score);
