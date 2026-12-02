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
