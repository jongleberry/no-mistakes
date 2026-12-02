-- A qualified scalar wildcard needs only the selected input layout.
SELECT to_jsonb(v)
FROM view_people v CROSS JOIN (
  SELECT (SELECT i.* FROM (VALUES (1)) i(score) CROSS JOIN (VALUES (2)) j(w))
) d
WHERE v.id = 1;

-- Nested cross-join aliases retain separate output dependencies.
SELECT to_jsonb(v.*) FROM view_people v
JOIN (
  (LATERAL (SELECT 1 AS id, to_jsonb(v.*) AS payload) d CROSS JOIN (VALUES (0)) p(n)) x
  CROSS JOIN (VALUES (0)) r(m)
) j USING (id);
SELECT to_jsonb(v.*) FROM view_people v
JOIN (
  (LATERAL (SELECT (to_jsonb(v.*)->>'id')::bigint AS id) d CROSS JOIN (VALUES (0)) p(n)) x
  CROSS JOIN (VALUES (0)) r(m)
) j USING (id);
SELECT to_jsonb(v.*) FROM view_people v
JOIN (
  (LATERAL (SELECT to_jsonb(v.*) AS payload) d
   JOIN (VALUES (1), (2)) p(id) ON p.id = (d.payload->>'id')::bigint) x
  CROSS JOIN (VALUES (0)) r(m)
) j USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN (
   ((VALUES (1)) p(id) LEFT JOIN (VALUES (2)) q(n) ON false) x
   CROSS JOIN (VALUES (0)) r(m)
) j ON v.id = COALESCE(j.id, 0);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN (
   ((VALUES (1)) p(id) LEFT JOIN (VALUES (2)) q(n) ON false) x
   CROSS JOIN (VALUES (0)) r(m)
) j ON v.id = COALESCE(j.n, 0);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN (
   ((VALUES (1)) p(id) LEFT JOIN (VALUES (2)) q(n) ON false) x
   CROSS JOIN ((VALUES (1)) r(m) CROSS JOIN (VALUES (2)) s(z)) b
) j ON v.id = COALESCE(j.m, 0);

SELECT to_jsonb(v.*)
FROM view_people v
JOIN (
   (VALUES (1)) p(id)
   LEFT JOIN ((VALUES (2)) q(n) CROSS JOIN (VALUES (0)) r(m)) x ON false
) j ON v.id = COALESCE(j.n, 0);

SELECT to_jsonb(v)
FROM view_people v
CROSS JOIN (
  SELECT (
    WITH c(score) AS (VALUES (1))
    SELECT c.* FROM c
  )
) d
WHERE v.id = 1;
