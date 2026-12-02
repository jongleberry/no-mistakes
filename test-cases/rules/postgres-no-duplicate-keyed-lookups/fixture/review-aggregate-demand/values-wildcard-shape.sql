SELECT (
  SELECT count(*) FROM LATERAL (VALUES (p.*, 1)) t
)
FROM (VALUES (1, 2, 3)) p(x, y, z);
SELECT (
  SELECT count(*) FROM LATERAL (VALUES ((p.*), 1)) t
)
FROM (VALUES (1, 2, 3)) p(x, y, z);
SELECT (
  SELECT count(*) FROM LATERAL (VALUES (p.x, 1)) t
)
FROM (VALUES (1, 2, 3)) p(x, y, z);
