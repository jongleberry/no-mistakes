-- Lateral queries without aliases can select rows of a named joined output.
SELECT to_jsonb(v.*) FROM view_people v JOIN (
  (VALUES (1), (2)) p(id)
  CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) q
  CROSS JOIN LATERAL (SELECT 1 WHERE p.id = (to_jsonb(v.*)->>'id')::bigint)
) j USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN (
  (VALUES (1), (2)) p(id)
  CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) q
  CROSS JOIN LATERAL (SELECT 1)
) j USING (id);
