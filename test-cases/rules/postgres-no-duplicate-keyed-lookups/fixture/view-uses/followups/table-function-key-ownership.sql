SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN unnest(ARRAY[(to_jsonb(v.*)->>'id')::int]) AS p(k)
JOIN LATERAL (SELECT k AS id FROM (VALUES (0)) AS k(n)) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN unnest(ARRAY[1]) AS p(k)
JOIN LATERAL (SELECT k AS id FROM (VALUES (0)) AS k(n)) d USING (id)
WHERE v.id = 1;
