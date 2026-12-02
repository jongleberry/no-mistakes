-- The output label belongs to the preceding table expanded by p.*.
SELECT d.* FROM (VALUES ('peer')) p(display_name)
CROSS JOIN LATERAL (
  SELECT DISTINCT ON (display_name) p.*, to_jsonb(v.*) AS payload
  FROM view_people v CROSS JOIN (VALUES (1)) i(dummy)
  WHERE v.id = 1 ORDER BY display_name
) d;

-- Local columns bound inside a lateral factor do not correlate to the view.
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN LATERAL (SELECT n AS k FROM (VALUES (1)) p(n)) d WHERE v.id = d.k;
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN LATERAL (SELECT id AS k) d WHERE v.id = d.k;

-- A lateral USING or NATURAL key must be independent of the view.
SELECT to_jsonb(v.*) FROM view_people v
JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS id) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v
NATURAL JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS id) d;
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (SELECT 1 AS id) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v NATURAL JOIN LATERAL (SELECT 1 AS id) d;
SELECT to_jsonb(v.*) FROM view_people v JOIN (
  (VALUES (1)) n(dummy) CROSS JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS id) d
) j USING (id);

-- Database qualification preserves schema and relation identity.
SELECT to_jsonb(view_people.*) FROM public.view_people
CROSS JOIN (VALUES (1)) p(dummy)
WHERE public.view_people.id = COALESCE(postgres.public.view_people.id, 0);
SELECT to_jsonb(postgres.public.view_people.*) FROM postgres.public.view_people
CROSS JOIN (VALUES (1)) p(dummy)
WHERE postgres.public.view_people.id = COALESCE(1, 0);
SELECT to_jsonb(view_people.*), postgres.public.view_people.display_name FROM public.view_people
CROSS JOIN (VALUES (1)) p(dummy)
WHERE public.view_people.id = 1;

-- A reused alias names the visible relation rather than the hidden table.
SELECT to_jsonb(v.*), no_alias_columns.* FROM view_people v
CROSS JOIN no_alias_columns hidden CROSS JOIN notes no_alias_columns
WHERE v.id = 1 ORDER BY display_name;

-- A column takes precedence over a bare join-row alias.
SELECT to_jsonb(w.*), v FROM view_alias_columns w
CROSS JOIN ((VALUES (1)) a(id) JOIN (VALUES (1)) b(id) USING (id)) v WHERE w.id = 1;
SELECT to_jsonb(w.*), v FROM view_people w
CROSS JOIN ((VALUES (1)) a(id) JOIN (VALUES (1)) b(id) USING (id)) v WHERE w.id = 1;

-- A parenthesized row expression can bind to a composite column instead of an alias.
SELECT to_jsonb(v.*), (v).display_name FROM view_people v
CROSS JOIN (VALUES (1)) p(dummy) WHERE v.id = 1;
SELECT to_jsonb(v.*), (v).owner_id FROM view_people v
CROSS JOIN (VALUES (ROW(1)::no_alias_columns)) p(v) WHERE v.id = 1;

-- The unnamed predicate output has the ordinary ?column? label.
SELECT to_jsonb(v) FROM view_people v CROSS JOIN (SELECT 1 IS NULL) d WHERE v.id = 1;

-- The key can be independent even when another output reads the view.
SELECT d.payload FROM view_people v
CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload, 1 AS lookup_id) d
WHERE v.id = d.lookup_id;
SELECT d.payload FROM view_people v
CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload, v.id AS lookup_id) d
WHERE v.id = d.lookup_id;
SELECT d.payload FROM view_people v
JOIN LATERAL (SELECT to_jsonb(v.*) AS payload, 1 AS id) d USING (id);

-- Resolve a preceding input column, including a column from an earlier lateral input.
SELECT to_jsonb(v.*) FROM view_people v CROSS JOIN (VALUES (1)) p(k)
CROSS JOIN LATERAL (SELECT k) d WHERE v.id = d.k;
SELECT d.payload FROM view_people v
CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload, 1 AS lookup_id) d
CROSS JOIN LATERAL (SELECT lookup_id) k WHERE v.id = k.lookup_id;
SELECT d.payload FROM view_people v
CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload, v.id AS lookup_id) d
CROSS JOIN LATERAL (SELECT lookup_id) k WHERE v.id = k.lookup_id;

-- Sorting labels refer to output expressions, whose inputs still carry dependencies.
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN LATERAL (SELECT 1 AS k ORDER BY k) d WHERE v.id = d.k;
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN LATERAL (SELECT DISTINCT ON (k) 1 AS k) d WHERE v.id = d.k;
SELECT d.payload FROM view_people v
CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload, (to_jsonb(v.*)->>'id')::int AS k ORDER BY k) d
WHERE v.id = d.k;

-- Primitive expressions and subscript-only access have PostgreSQL output labels.
SELECT to_jsonb(v) FROM view_people v CROSS JOIN (SELECT (ARRAY[1])[1]) d WHERE v.id = 1;
SELECT to_jsonb(v) FROM view_people v CROSS JOIN (SELECT 1 BETWEEN 0 AND 2) d WHERE v.id = 1;
SELECT to_jsonb(v) FROM view_people v CROSS JOIN (SELECT 1 IN (1, 2)) d WHERE v.id = 1;
SELECT to_jsonb(v) FROM view_people v CROSS JOIN (SELECT 'a' LIKE 'a') d WHERE v.id = 1;
SELECT to_jsonb(v) FROM view_people v
CROSS JOIN (SELECT EXTRACT(year FROM DATE '2024-01-01')) d WHERE v.id = 1;

-- A wildcard label wins when it exists. Otherwise, j is the whole join row.
SELECT n.*, j.embedded FROM notes n
CROSS JOIN (view_people v CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS embedded) p) j
WHERE j.id = 1 ORDER BY j;
SELECT n.*, j.embedded FROM (VALUES (1)) n(j)
CROSS JOIN (view_people v CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS embedded) p) j
WHERE j.id = 1 ORDER BY j;
