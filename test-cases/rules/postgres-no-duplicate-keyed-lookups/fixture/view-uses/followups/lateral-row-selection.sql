-- The retained USING column depends on the view before individual lateral inputs.
SELECT to_jsonb(v.*) FROM view_people v LEFT JOIN (VALUES (0)) p(id) USING (id)
JOIN LATERAL (SELECT id AS k) d ON v.id = d.k;

-- Sort aliases and ordinals can select the current view ID from otherwise independent values.
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.k AS id, p.k = (to_jsonb(v.*)->>'id')::int AS pick
  FROM (VALUES (1), (2)) p(k) ORDER BY pick DESC LIMIT 1
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.k AS id, p.k = (to_jsonb(v.*)->>'id')::int AS pick
  FROM (VALUES (1), (2)) p(k) ORDER BY 2 DESC FETCH FIRST 1 ROW ONLY
) d USING (id);

-- A cross join alias exposes dependencies of the selected column.
SELECT to_jsonb(v.*) FROM view_people v JOIN (
  LATERAL (SELECT 1 AS id, to_jsonb(v.*) AS payload) d CROSS JOIN (VALUES (0)) p(n)
) j USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN (
  LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS id) d CROSS JOIN (VALUES (0)) p(n)
) j USING (id);
