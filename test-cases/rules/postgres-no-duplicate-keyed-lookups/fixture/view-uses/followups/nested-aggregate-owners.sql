SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
  SELECT (SELECT sum(p.n)) AS id,
         CASE WHEN (to_jsonb(v.*)->>'id')::int = 2 THEN 0 ELSE p.seq END AS bucket
  FROM (VALUES (1, 1), (1, 2)) p(n, seq)
  GROUP BY 2
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
  SELECT (SELECT sum(p.n) FROM (VALUES (1)) p(n)) AS id,
         CASE WHEN (to_jsonb(v.*)->>'id')::int = 2 THEN 0 ELSE p.seq END AS bucket
  FROM (VALUES (1, 1), (1, 2)) p(n, seq)
  GROUP BY 2
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
  SELECT (SELECT (SELECT sum(n))) AS id,
         CASE WHEN (to_jsonb(v.*)->>'id')::int = 2 THEN 0 ELSE p.seq END AS bucket
  FROM (VALUES (1, 1), (1, 2)) p(n, seq)
  GROUP BY 2
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
  SELECT (SELECT sum(n) FROM (VALUES (1)) q(n)) AS id,
         CASE WHEN (to_jsonb(v.*)->>'id')::int = 2 THEN 0 ELSE p.seq END AS bucket
  FROM (VALUES (1, 1), (1, 2)) p(n, seq)
  GROUP BY 2
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
  SELECT (SELECT count(p.*)) AS id,
         CASE WHEN (to_jsonb(v.*)->>'id')::int = 2 THEN 0 ELSE p.seq END AS bucket
  FROM (VALUES (1, 1), (1, 2)) p(n, seq)
  GROUP BY 2
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
  SELECT (SELECT count(p)) AS id,
         CASE WHEN (to_jsonb(v.*)->>'id')::int = 2 THEN 0 ELSE p.seq END AS bucket
  FROM (VALUES (1, 1), (1, 2)) p(n, seq)
  GROUP BY 2
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
  SELECT (SELECT sum(1) FILTER (WHERE p.n > 0)) AS id,
         CASE WHEN (to_jsonb(v.*)->>'id')::int = 2 THEN 0 ELSE p.seq END AS bucket
  FROM (VALUES (1, 1), (1, 2)) p(n, seq)
  GROUP BY 2
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
  SELECT (SELECT sum(p.n + q.m) FROM (VALUES (0)) q(m)) AS id,
         CASE WHEN (to_jsonb(v.*)->>'id')::int = 2 THEN 0 ELSE p.seq END AS bucket
  FROM (VALUES (1, 1), (1, 2)) p(n, seq)
  GROUP BY 2, p.n
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN LATERAL (
  SELECT (SELECT percentile_disc(1.0) WITHIN GROUP (ORDER BY p.n)) AS id,
         CASE WHEN (to_jsonb(v.*)->>'id')::int = 2 THEN 0 ELSE p.seq END AS bucket
  FROM (VALUES (1, 1), (2, 2)) p(n, seq)
  GROUP BY 2
) d USING (id);
