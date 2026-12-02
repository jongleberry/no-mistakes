-- The scalar wildcard inherits the enclosing input column name.
SELECT to_jsonb(score.*)
FROM view_people score
CROSS JOIN (SELECT (SELECT i.*) FROM (VALUES (1)) i(score)) d
WHERE score.id = 1
ORDER BY score;

-- An unnamed right-side column carries the left-join match dependency.
SELECT to_jsonb(v.*)
FROM view_ids v CROSS JOIN (VALUES (0)) a(n)
LEFT JOIN (SELECT 1 AS k) ON v.id = 1
CROSS JOIN LATERAL (SELECT k AS id) d
WHERE v.id = COALESCE(d.id, 2);
SELECT to_jsonb(v.*)
FROM view_ids v CROSS JOIN (VALUES (0)) a(n)
LEFT JOIN (SELECT 1 AS k) ON TRUE
CROSS JOIN LATERAL (SELECT k AS id) d
WHERE v.id = COALESCE(d.id, 2);

-- The scalar function column binds before the whole-row alias k.
SELECT to_jsonb(v.*)
FROM view_ids v CROSS JOIN pg_catalog.unnest(ARRAY[(SELECT (to_jsonb(v.*)->>'id')::bigint)]) AS k
JOIN LATERAL (SELECT k AS id FROM (VALUES (0)) AS k(n)) d USING (id);
SELECT to_jsonb(v.*)
FROM view_ids v CROSS JOIN pg_catalog.unnest(ARRAY[(SELECT (to_jsonb(v.*)->>'id')::bigint)]::bigint[]) AS k
JOIN LATERAL (SELECT k AS id FROM (VALUES (0)) AS k(n)) d USING (id);
SELECT to_jsonb(v.*)
FROM view_ids v CROSS JOIN pg_catalog.unnest(ARRAY[1]) AS k
JOIN LATERAL (SELECT k AS id FROM (VALUES (0)) AS k(n)) d USING (id);

-- Parentheses retain output dependencies and outer row selection.
SELECT d.payload
FROM view_ids v
CROSS JOIN LATERAL ((SELECT to_jsonb(v.*) AS payload, 1 AS lookup_id)) d
WHERE v.id = d.lookup_id;
SELECT d.payload
FROM view_ids v
CROSS JOIN LATERAL ((
  SELECT to_jsonb(v.*) AS payload, (to_jsonb(v.*)->>'id')::bigint AS lookup_id
)) d
WHERE v.id = d.lookup_id;
SELECT to_jsonb(v.*)
FROM view_ids v JOIN LATERAL (
  (SELECT p.n AS id, ((to_jsonb(v.*)->>'id')::bigint = p.n)::int AS pick
   FROM (VALUES (1), (2)) p(n)) ORDER BY pick DESC LIMIT 1
) d USING (id);

-- GROUP BY k resolves to the known input column from generate_series.
SELECT to_jsonb(v.*)
FROM view_ids v JOIN LATERAL (
  SELECT 1 AS id, (to_jsonb(v.*)->>'id')::bigint AS k
  FROM pg_catalog.generate_series(1, 2) WITH ORDINALITY AS k
  GROUP BY k HAVING count(*) = 1
) d USING (id);

-- A schema-qualified wildcard is an additional read of the unaliased view.
SELECT public.view_people.*, to_jsonb(view_people.*)
FROM view_people CROSS JOIN (VALUES (0)) a(n)
WHERE view_people.id = 1;
SELECT to_jsonb(view_people.*)
FROM view_people CROSS JOIN (VALUES (0)) a(n)
WHERE view_people.id = 1 AND to_jsonb(public.view_people.*) IS NOT NULL;
