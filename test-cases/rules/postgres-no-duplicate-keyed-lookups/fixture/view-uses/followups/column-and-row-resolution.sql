SELECT to_jsonb(v) FROM view_people v
CROSS JOIN (SELECT TIMESTAMP '2024-01-01' AT TIME ZONE 'UTC') d
WHERE v.id = 1;

SELECT DISTINCT ON (id) j.*, to_jsonb(v.*) FROM view_people v
CROSS JOIN (no_alias_columns n NATURAL LEFT JOIN (VALUES (0)) p(x)) j WHERE v.id = 1;
SELECT DISTINCT ON (id) j.*, to_jsonb(v.*) FROM view_people v
CROSS JOIN (no_alias_columns n NATURAL LEFT JOIN (VALUES (0)) p(x)
  CROSS JOIN (VALUES (1)) q(id)) j WHERE v.id = 1;
SELECT to_jsonb(v.*) FROM view_people v, no_alias_columns n
NATURAL LEFT JOIN (VALUES (0)) p(x) WHERE id = 1;

SELECT 1 AS id, to_jsonb(v.*) AS payload FROM view_people v
LEFT JOIN (VALUES (1)) p(id) USING (id) WHERE v.id = 1 GROUP BY (id, payload);

SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN ((VALUES (1)) p(k) CROSS JOIN (VALUES (2)) q(x)) j
CROSS JOIN LATERAL (SELECT k AS lookup_id) d WHERE v.id = d.lookup_id;
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN ((VALUES (2)) q(x) CROSS JOIN LATERAL
  (SELECT (to_jsonb(v.*)->>'id')::int AS k) p) j
CROSS JOIN LATERAL (SELECT k AS lookup_id) d WHERE v.id = d.lookup_id;

SELECT to_jsonb(view_people.*), public.view_people.display_name FROM view_people
CROSS JOIN (VALUES (0)) p(x) WHERE view_people.id = 1;
SELECT to_jsonb(v.*), app.view_people.k FROM view_people v
CROSS JOIN app.view_people WHERE v.id = 1;
SELECT to_jsonb(view_people.*) FROM public.view_people CROSS JOIN (VALUES (0)) p(x)
WHERE view_people.id = 1 AND EXISTS
  (SELECT 1 FROM view_people WHERE public.view_people.enabled);

SELECT n.*, j.embedded, (SELECT j FROM no_alias_columns x LIMIT 1) FROM notes n
CROSS JOIN (view_people v CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS embedded) p) j
WHERE j.id = 1;
SELECT n.*, j.embedded, (SELECT j FROM (VALUES ('inner')) x(j)) FROM notes n
CROSS JOIN (view_people v CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS embedded) p) j
WHERE j.id = 1;

MERGE INTO merge_payloads p USING view_people v ON v.id = 1 AND p.payload IS NOT NULL
WHEN MATCHED THEN UPDATE SET payload = to_jsonb(v.*)
WHEN NOT MATCHED BY SOURCE THEN UPDATE SET payload = NULL
RETURNING to_jsonb(v.*);

SELECT to_jsonb(v) FROM view_people v
CROSS JOIN (SELECT CAST('1' AS BIT VARYING)) d WHERE v.id = 1;

SELECT (SELECT to_jsonb(view_people.*) FROM view_people
  CROSS JOIN LATERAL (SELECT app.view_people.k AS lookup_id) d
  WHERE view_people.id = d.lookup_id)
FROM app.view_people;
SELECT to_jsonb(view_people.*) FROM view_people
CROSS JOIN LATERAL (SELECT (to_jsonb(public.view_people.*)->>'id')::bigint AS lookup_id) d
WHERE view_people.id = d.lookup_id;

SELECT n.*, to_jsonb(v.*) FROM view_people v
JOIN notes n USING (id) AS merged WHERE v.id = 1 ORDER BY merged;
SELECT n.*, to_jsonb(v.*) FROM view_people v
JOIN notes n USING (id) AS display_name WHERE v.id = 1 ORDER BY display_name;

SELECT to_jsonb(v) FROM view_people v
CROSS JOIN (SELECT INTERVAL '1 day') d WHERE v.id = 1;

SELECT j.payload FROM (view_people v
  CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) r
  CROSS JOIN notes p(x)) j WHERE j.id = 1;

SELECT to_jsonb(b.*)
FROM (view_people a(other_id, other_name, other_enabled)
  CROSS JOIN view_people b(id, display_name, enabled))
JOIN (VALUES (1)) fixed(id) USING (id);

SELECT to_jsonb(v) FROM view_people v
CROSS JOIN (SELECT NULL::regclass) d WHERE v.id = 1;

SELECT j.embedded FROM (view_people v
  CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS embedded) p
  CROSS JOIN (VALUES (1)) q(k)) j
CROSS JOIN LATERAL (SELECT j.k AS lookup_id) d WHERE j.id = d.lookup_id;
SELECT j.embedded FROM (view_people v
  CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS embedded) p
  CROSS JOIN (VALUES (1)) q(k)) j
CROSS JOIN LATERAL (SELECT j.id AS lookup_id) d WHERE j.id = d.lookup_id;

SELECT to_jsonb(v) FROM view_people v
CROSS JOIN (SELECT NULL::tsvector, NULL::tsquery) d WHERE v.id = 1;

SELECT to_jsonb(v) FROM view_people v CROSS JOIN (
  SELECT (SELECT d.* FROM (
    SELECT (SELECT i.* FROM (VALUES (1)) i(v) CROSS JOIN (VALUES (2)) j(w))
  ) d(x))
) p WHERE v.id = 1;

SELECT to_jsonb(v.*) FROM (view_people v CROSS JOIN no_alias_columns n)
JOIN (VALUES (1)) fixed(owner_id) USING (owner_id) AS merged
WHERE v.id = 1 ORDER BY merged;
SELECT n.*, to_jsonb(v.*) FROM (view_people v CROSS JOIN no_alias_columns n)
JOIN (VALUES (1)) fixed(owner_id) USING (owner_id) AS merged
WHERE v.id = 1 ORDER BY merged;

-- An unqualified inner FROM can match a schema-qualified reference before the outer FROM.
SELECT (SELECT to_jsonb(view_people.*) FROM view_people
        JOIN LATERAL (SELECT (to_jsonb(public.view_people.*)->>'id')::int AS id) d USING (id)
        ORDER BY view_people.id
        LIMIT 1)
FROM public.view_people WHERE public.view_people.id = 2;
SELECT (SELECT to_jsonb(view_people.*) FROM view_people
        NATURAL JOIN LATERAL (SELECT (to_jsonb(public.view_people.*)->>'id')::int AS id) d
        ORDER BY view_people.id
        LIMIT 1)
FROM public.view_people WHERE public.view_people.id = 2;
SELECT (SELECT to_jsonb(view_people.*) FROM view_people
        NATURAL JOIN LATERAL (SELECT app.view_people.k AS id) d)
FROM app.view_people;

-- VALUES output names follow the expanded projection width.
SELECT to_jsonb(v.*) FROM view_people v CROSS JOIN (VALUES (1, 2)) p(a, b)
WHERE v.id = 1 AND EXISTS (VALUES (p.*) ORDER BY column2);
SELECT to_jsonb(v.*) FROM view_people v CROSS JOIN (VALUES (1, 2)) p(a, b)
WHERE v.id = 1 AND EXISTS (VALUES (p.*, 3) ORDER BY column3);
SELECT to_jsonb(v.*) FROM view_people v CROSS JOIN (VALUES (1, 2)) p(a, b)
WHERE v.id = 1 AND EXISTS (VALUES (p.*, 3) ORDER BY column2 + v.id);

-- Physical column aliases participate in NATURAL matching.
SELECT to_jsonb(v.*) FROM view_people v,
  no_alias_columns AS p(k)
  NATURAL LEFT JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS k) q
  CROSS JOIN LATERAL (SELECT k AS id) d
WHERE v.id = d.id;

-- A physical input in a nearer scope owns its cataloged column.
SELECT (SELECT to_jsonb(view_people.*) FROM view_people
  JOIN LATERAL (SELECT id AS lookup_id) d ON view_people.id = d.lookup_id LIMIT 1)
FROM (VALUES (99)) p(id);
SELECT (SELECT to_jsonb(view_people.*) FROM view_people
  JOIN LATERAL (SELECT k AS id) d USING (id) LIMIT 1)
FROM (VALUES (1)) p(k);

-- Catalog column names decide whether a NATURAL join retains its left value.
SELECT to_jsonb(v.*) FROM view_people v NATURAL LEFT JOIN (VALUES (1)) p(k)
CROSS JOIN LATERAL (SELECT k AS id) d WHERE v.id = d.id;
SELECT to_jsonb(v.*) FROM view_people v NATURAL LEFT JOIN (VALUES ('1')) p(display_name)
CROSS JOIN LATERAL (SELECT display_name::int AS id) d WHERE v.id = d.id;
SELECT to_jsonb(v.*) FROM view_people v,
  no_alias_columns p
  NATURAL LEFT JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS owner_id) q
  CROSS JOIN LATERAL (SELECT owner_id AS id) d
WHERE v.id = d.id;
SELECT to_jsonb(v.*) FROM view_people v,
  no_alias_columns p
  NATURAL LEFT JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS k) q
  CROSS JOIN LATERAL (SELECT k AS id) d
WHERE v.id = d.id;

-- VALUES can expand a joined row or use catalog column widths.
SELECT to_jsonb(v.*) FROM view_people v(id, column2, enabled)
CROSS JOIN ((VALUES (1)) lhs(a) CROSS JOIN (VALUES (2)) rhs(b)) p
WHERE v.id = 1 AND EXISTS (VALUES (p.*) ORDER BY column2);
SELECT to_jsonb(v.*) FROM view_people v(id, column2, enabled) CROSS JOIN notes p
WHERE v.id = 1 AND EXISTS (VALUES (p.*) ORDER BY column2);
SELECT to_jsonb(v.*) FROM view_people v(id, column2, enabled) CROSS JOIN no_alias_columns p
WHERE v.id = 1 AND EXISTS (VALUES (p.*) ORDER BY column2);
SELECT to_jsonb(v.*) FROM view_people v(id, column2, enabled) CROSS JOIN uncataloged_notes p
WHERE v.id = 1 AND EXISTS (VALUES (p.*) ORDER BY column2);

-- A merged ID still carries the lateral key's catalog guard into the WHERE proof.
SELECT (SELECT to_jsonb(view_people.*) FROM view_people
  LEFT JOIN (VALUES (1)) p(id) USING (id) AS merged
  CROSS JOIN LATERAL (SELECT app.view_people.k AS lookup_id) d
  WHERE merged.id = d.lookup_id)
FROM app.view_people;
SELECT (SELECT to_jsonb(view_people.*) FROM view_people
  LEFT JOIN (VALUES (1)) p(id) USING (id) AS merged
  CROSS JOIN LATERAL (SELECT (to_jsonb(public.view_people.*)->>'id')::int AS lookup_id) d
  WHERE merged.id = d.lookup_id LIMIT 1)
FROM public.view_people;
