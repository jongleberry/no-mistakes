SELECT p.id FROM players p
WHERE p.active AND (
  SELECT b.retired_at IS NULL
  FROM scores s
  JOIN badges b ON b.id = s.badge
  WHERE s.player = p.id ORDER BY s.points DESC LIMIT 1
);

SELECT p.id FROM players p
JOIN LATERAL (
  SELECT b.retired_at IS NULL AS live FROM badges b
  WHERE b.player = p.id ORDER BY b.points DESC LIMIT 1
) best ON best.live;

SELECT p.id FROM players p
CROSS JOIN LATERAL (
  SELECT b.retired_at AS retirement FROM badges b
  WHERE b.player = p.id ORDER BY b.points DESC LIMIT 1
) best WHERE best.retirement IS NULL;

SELECT (SELECT b.retired_at IS NULL FROM badges b LIMIT 1);
SELECT 1 WHERE (SELECT b.retired_at IS NULL FROM badges b LIMIT 1) OR $1;
SELECT 1 WHERE NOT (SELECT b.retired_at IS NULL FROM badges b LIMIT 1);
SELECT 1 WHERE (SELECT b.retired_at IS NULL FROM badges b LIMIT 1) IS NOT NULL;
SELECT 1 WHERE COALESCE((SELECT b.retired_at IS NULL FROM badges b LIMIT 1), true);
SELECT 1 WHERE EXISTS (SELECT b.retired_at IS NULL FROM badges b LIMIT 1);
SELECT p.id FROM players p LEFT JOIN LATERAL (
  SELECT b.retired_at IS NULL AS live FROM badges b LIMIT 1
) best ON best.live;
SELECT 1 WHERE (
  SELECT a.retired_at IS NULL FROM badges a
  JOIN badges b ON b.id = a.parent LIMIT 1
);
SELECT 1 FROM badges unfiltered
WHERE (SELECT b.retired_at IS NULL FROM badges b LIMIT 1);
SELECT best.live FROM LATERAL (
  SELECT b.retired_at IS NULL AS live FROM badges b LIMIT 1
) best;

SELECT s.id
FROM scores s
-- no-mistakes-disable-next-line postgres-required-predicates: audit retired badges
JOIN badges b ON b.id = s.badge;

SELECT s.id
-- no-mistakes-disable-next-line postgres-required-predicates: historical placement
FROM scores s
JOIN badges b ON b.id = s.badge;

SELECT p.id FROM players p LEFT JOIN LATERAL (
  SELECT b.id, b.retired_at IS NULL FROM badges b LIMIT 1
) best(id, live) ON true WHERE best.live IS TRUE;
SELECT 1 FROM LATERAL (
  SELECT retired_at FROM badges LIMIT 1
) best WHERE best.retired_at IS NULL;
SELECT 1 FROM LATERAL (
  SELECT b.retired_at FROM badges b LIMIT 1
) best WHERE best.retired_at IS NOT NULL;
SELECT 1 FROM LATERAL (
  SELECT b.retired_at IS NULL AS live FROM badges b LIMIT 1
) best WHERE best.live OR $1;
SELECT 1 WHERE (SELECT b.retired_at IS NULL FROM badges b LIMIT 2);
SELECT 1 WHERE (SELECT b.retired_at IS NULL FROM badges b);
SELECT 1 WHERE (SELECT b.retired_at IS NULL FROM badges b LIMIT 1) IS TRUE;
