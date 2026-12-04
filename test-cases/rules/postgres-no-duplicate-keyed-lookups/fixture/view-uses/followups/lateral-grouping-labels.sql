-- Direct and ordinal GROUP BY expressions select the same independent scalar key.
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT 1 AS id, CASE WHEN ((SELECT to_jsonb(v.*))->>'id')::bigint = 2 THEN 0 ELSE p.seq END AS bucket
  FROM (VALUES (1, 1), (1, 2)) p(n, seq)
  GROUP BY CASE WHEN ((SELECT to_jsonb(v.*))->>'id')::bigint = 2 THEN 0 ELSE p.seq END
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT 1 AS id, CASE WHEN ((SELECT to_jsonb(v.*))->>'id')::bigint = 2 THEN 0 ELSE p.seq END AS bucket
  FROM (VALUES (1, 1), (1, 2)) p(n, seq)
  GROUP BY 2
) d USING (id);

-- Group membership affects both qualified and bare local aggregate arguments.
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT sum(p.n) AS id, CASE WHEN ((SELECT to_jsonb(v.*))->>'id')::bigint = 2 THEN 0 ELSE p.seq END AS bucket
  FROM (VALUES (1, 1), (1, 2)) p(n, seq)
  GROUP BY 2
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT sum(n) AS id, CASE WHEN ((SELECT to_jsonb(v.*))->>'id')::bigint = 2 THEN 0 ELSE p.seq END AS bucket
  FROM (VALUES (1, 1), (1, 2)) p(n, seq)
  GROUP BY CASE WHEN ((SELECT to_jsonb(v.*))->>'id')::bigint = 2 THEN 0 ELSE p.seq END
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT 1 AS id, CASE WHEN ((SELECT to_jsonb(v.*))->>'id')::bigint = 2 THEN 0 ELSE p.seq END AS bucket
  FROM (VALUES (1, 1), (1, 2)) p(n, seq)
  GROUP BY CASE WHEN ((SELECT to_jsonb(v.*))->>'id')::bigint = 2 THEN 0 ELSE p.seq END
  ORDER BY bucket LIMIT 1
) d USING (id);

-- Alias-free VALUES columns participate in bare name lookup.
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN (VALUES (1))
JOIN LATERAL (SELECT column1 AS id) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN LATERAL (VALUES ((to_jsonb(v.*)->>'id')::bigint))
JOIN LATERAL (SELECT column1 AS id) d USING (id);

-- An unqualified overload can determine whether the independent-looking key is emitted.
CREATE FUNCTION public.lower(integer) RETURNS SETOF integer LANGUAGE sql AS
  'SELECT $1 WHERE $1 > 0';
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.k AS id, lower(CASE WHEN p.k = (to_jsonb(v.*)->>'id')::int THEN 1 ELSE 0 END) AS payload
  FROM (VALUES (1), (2)) p(k)
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.k AS id, pg_catalog.lower((to_jsonb(v.*)->>'id')::text) AS payload
  FROM (VALUES (1), (2)) p(k)
) d USING (id);

SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT sum(j.n) AS id, (to_jsonb(v.*)->>'id')::int AS bucket
  FROM ((VALUES (0, 1, 1), (0, 2, 1)) p(k, bucket, n)
        JOIN (VALUES (0)) q(k) USING (k)) j(renamed)
  GROUP BY bucket
) d USING (id);

SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT sum(j.n) AS id, (to_jsonb(v.*)->>'id')::int AS bucket
  FROM ((VALUES (0, 1, 1), (0, 2, 1)) p(k, bucket, n)
        NATURAL JOIN (VALUES (0)) q(k)) j(renamed)
  GROUP BY bucket
) d USING (id);
