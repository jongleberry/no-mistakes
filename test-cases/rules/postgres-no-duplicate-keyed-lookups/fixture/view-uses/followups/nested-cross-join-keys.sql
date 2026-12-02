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
