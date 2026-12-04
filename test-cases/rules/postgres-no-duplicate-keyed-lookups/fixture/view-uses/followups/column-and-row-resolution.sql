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

SELECT (SELECT to_jsonb(view_people.*) FROM view_people
  LEFT JOIN (VALUES (1)) p(id) USING (id) AS merged
  WHERE merged.id = app.view_people.k)
FROM app.view_people;
SELECT (SELECT to_jsonb(view_people.*)
  FROM (view_people CROSS JOIN no_alias_columns n)
  LEFT JOIN (VALUES (1)) p(id) USING (id) AS merged
  CROSS JOIN LATERAL (SELECT app.view_people.k AS lookup_id) d
  WHERE merged.id = d.lookup_id)
FROM app.view_people;

-- A scoped alias is still a whole-row read when VALUES lacks the output name.
SELECT to_jsonb(column2.*) FROM view_people column2 CROSS JOIN no_alias_columns p
WHERE column2.id = 1
  AND EXISTS (VALUES (p.*) ORDER BY column2)
  AND EXISTS (VALUES (p.*) ORDER BY column2);

-- Merged aliases and materialized views expose their wildcard width.
SELECT to_jsonb(v.*) FROM view_people v(id, column2, enabled),
  (VALUES (1)) lhs(id) JOIN (VALUES (1)) rhs(id) USING (id) AS merged
WHERE v.id = 1 AND EXISTS (VALUES (merged.*, 5) ORDER BY column2);
SELECT to_jsonb(v.*) FROM view_people v(id, column2, enabled) CROSS JOIN view_summary p
WHERE v.id = 1 AND EXISTS (VALUES (p.*) ORDER BY column2);
SELECT to_jsonb(v.*) FROM view_people v CROSS JOIN no_alias_columns p
CROSS JOIN (VALUES (1)) q(column2)
WHERE v.id = 1 AND EXISTS (VALUES (p.*) ORDER BY column2);

-- A positional alias leaves the other catalog columns in their original positions.
SELECT to_jsonb(v.*) FROM view_people v,
  notes p(x)
  NATURAL LEFT JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS owner_id) q
  CROSS JOIN LATERAL (SELECT owner_id AS id) d
WHERE v.id = d.id;
SELECT to_jsonb(v.*) FROM view_people v,
  uncataloged_notes p
  NATURAL LEFT JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS b) q
  CROSS JOIN LATERAL (SELECT b AS id) d
WHERE v.id = d.id;

-- A scalar TABLE statement uses the qualified relation's exposed column.
SELECT (TABLE public.view_ids);

-- Conditional bindings retain a farther physical input and the nearer default-schema view.
SELECT to_jsonb(public.view_people.*),
  (SELECT to_jsonb(view_people.*) FROM view_people
   JOIN LATERAL (SELECT (to_jsonb(public.view_people.*)->>'id')::int AS id) d USING (id)
   LIMIT 1)
FROM public.view_people CROSS JOIN (VALUES (0)) p(n)
WHERE public.view_people.id = 2;
SELECT (SELECT to_jsonb(view_people.*) FROM view_people
  NATURAL JOIN LATERAL (SELECT id AS id) d LIMIT 1)
FROM (VALUES (99)) p(id);

-- Read a joined output column through its cataloged physical input.
SELECT j.payload FROM (
  view_people v CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) r
) j CROSS JOIN LATERAL (SELECT display_name::int AS lookup_id) d
WHERE j.id = d.lookup_id;

-- A scalar sort call preserves the independent ID of every row it orders.
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT 1 AS id FROM (VALUES (1), (2)) p(n)
  ORDER BY pg_catalog.abs(p.n - ((SELECT to_jsonb(v.*))->>'id')::int)
) d USING (id);

-- NATURAL matching considers the remaining columns after positional aliases.
SELECT to_jsonb(v.*) FROM view_people v NATURAL JOIN notes p(x) WHERE v.id = 1;
SELECT to_jsonb(v.*) FROM view_people v NATURAL JOIN notes p(x, y, z) WHERE v.id = 1;
SELECT to_jsonb(v.*) FROM view_people v NATURAL JOIN view_summary p(x) WHERE v.id = 1;
SELECT to_jsonb(v.*) FROM view_people v NATURAL JOIN alias_columns p(x) WHERE v.id = 1;

-- A short VALUES row can fall back to a nearer peer column.
SELECT to_jsonb(v.*) FROM view_people v(id, column2, enabled) CROSS JOIN no_alias_columns p
WHERE v.id = 1 AND EXISTS (
  SELECT 1 FROM (VALUES (1)) q(column2) WHERE EXISTS (VALUES (p.*) ORDER BY column2)
);
SELECT to_jsonb(v.*) FROM view_people v(id, column0, enabled) CROSS JOIN no_alias_columns p
WHERE v.id = 1 AND EXISTS (VALUES (p.*) ORDER BY column0);

-- A VALUES-led UNION exposes its explicit aliases after expanding p.*.
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN (VALUES (1, 2)) p(a, b)
CROSS JOIN LATERAL (VALUES (p.*) UNION ALL VALUES (3, 4)) d(x, y)
WHERE v.id = 1 ORDER BY y;
SELECT to_jsonb(v.*) FROM view_people v(id, y, enabled)
CROSS JOIN (VALUES (1, 2)) p(a, b)
CROSS JOIN LATERAL (VALUES (p.*) UNION ALL VALUES (3, 4)) d(x)
WHERE v.id = 1 ORDER BY y;

-- COALESCE can turn a null-extended peer into a row-dependent key.
SELECT to_jsonb(v.*) FROM view_people v
LEFT JOIN (VALUES (1)) d(k) ON v.id = COALESCE(1, 2)
WHERE v.id = COALESCE(d.k, 0);
SELECT to_jsonb(v.*) FROM view_people v
LEFT JOIN (VALUES (1)) d(k) ON v.id = COALESCE(1, 2)
WHERE v.id = d.k;
SELECT to_jsonb(v.*) FROM (VALUES (1)) d(k)
RIGHT JOIN view_people v ON v.id = COALESCE(1, 2)
WHERE v.id = COALESCE(d.k, 0);
SELECT to_jsonb(v.*) FROM view_people v
FULL JOIN (VALUES (1)) d(k) ON v.id = COALESCE(1, 2)
WHERE v.id = COALESCE(d.k, 0);
SELECT to_jsonb(v.*) FROM view_people v,
  (VALUES (1)) p(k) LEFT JOIN (VALUES (0)) q(k) USING (k) AS merged
WHERE v.id = COALESCE(merged.k, 0);

-- A local physical input claims a schema-qualified name only in its own schema.
SELECT to_jsonb(view_people.*) FROM public.view_people
JOIN LATERAL (
  SELECT (SELECT public.view_people.id FROM view_people LIMIT 1) AS id
) d USING (id);
SELECT to_jsonb(qualified_people.*) FROM app.qualified_people
JOIN LATERAL (
  SELECT (SELECT app.qualified_people.id FROM qualified_people LIMIT 1) AS id
) d USING (id);
SELECT to_jsonb(view_people.*) FROM public.view_people
JOIN LATERAL (
  WITH view_people AS (SELECT 1 AS id)
  SELECT (SELECT public.view_people.id FROM view_people LIMIT 1) AS id
) d USING (id);

-- The physical column takes precedence over an outer column with the same name.
SELECT to_jsonb(v.*) FROM view_people v
JOIN LATERAL (SELECT display_name::bigint AS id FROM notes LIMIT 1) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v
JOIN LATERAL (SELECT display_name::bigint AS id FROM no_alias_columns LIMIT 1) d USING (id);

-- NATURAL RIGHT JOIN retains a common catalog column from the right operand.
SELECT to_jsonb(v.*) FROM view_people v,
  LATERAL (SELECT (to_jsonb(v.*)->>'id')::bigint AS k) q
  NATURAL RIGHT JOIN app.view_people p
  CROSS JOIN LATERAL (SELECT k AS id) d
WHERE v.id = d.id;
SELECT to_jsonb(v.*) FROM view_people v,
  LATERAL (SELECT (to_jsonb(v.*)->>'id')::bigint AS k) q
  NATURAL RIGHT JOIN no_alias_columns p
  CROSS JOIN LATERAL (SELECT k AS id) d
WHERE v.id = d.id;

-- Only the visible relation alias supplies the wildcard width.
SELECT to_jsonb(v.*) FROM view_people v(id, column2, enabled)
CROSS JOIN no_alias_columns hidden CROSS JOIN notes no_alias_columns
WHERE v.id = 1 AND EXISTS (VALUES (no_alias_columns.*) ORDER BY column2);
SELECT to_jsonb(v.*) FROM view_people v(id, column2, enabled)
CROSS JOIN notes hidden CROSS JOIN no_alias_columns notes
WHERE v.id = 1 AND EXISTS (VALUES (notes.*) ORDER BY column2);

-- Explicit and catalog-backed names both preserve the right-hand value.
SELECT to_jsonb(v.*) FROM view_people v,
  LATERAL (SELECT (to_jsonb(v.*)->>'id')::bigint AS k) q
  NATURAL RIGHT JOIN (VALUES (1::bigint)) p(k)
  CROSS JOIN LATERAL (SELECT k AS id) d
WHERE v.id = d.id;
SELECT to_jsonb(v.*) FROM view_people v,
  LATERAL (SELECT (to_jsonb(v.*)->>'id')::bigint AS k) q
  NATURAL RIGHT JOIN notes p(k, owner_id, display_name)
  CROSS JOIN LATERAL (SELECT k AS id) d
WHERE v.id = d.id;
SELECT to_jsonb(v.*) FROM view_people v,
  notes p NATURAL LEFT JOIN (VALUES (1::bigint)) q(owner_id)
  CROSS JOIN LATERAL (SELECT owner_id AS id) d
WHERE v.id = d.id;

-- A qualified USING name in a lateral key reads the retained view value.
SELECT to_jsonb(v.*) FROM view_people v(id, owner_id, enabled)
LEFT JOIN (VALUES (1, '1')) p(id, owner_id) USING (id, owner_id) AS merged
CROSS JOIN LATERAL (SELECT merged.id AS k) d
WHERE v.id = d.k;

-- A VALUES sort label past a known row width resolves as an outer column.
SELECT to_jsonb(v.*) FROM view_people v(id, column2, enabled)
CROSS JOIN (VALUES (1)) p(k)
WHERE v.id = 1 AND EXISTS (VALUES (p.*) ORDER BY column2);

-- A nested named join sees the outer CTE and the physical peer's alias.
WITH local_ids AS (SELECT 1 AS n)
SELECT to_jsonb(v.*) FROM view_people v
JOIN LATERAL (
  SELECT 1 AS id FROM (local_ids c CROSS JOIN notes p(k)) j WHERE j.k = 1 LIMIT 1
) d USING (id);

-- GROUP BY chooses a local catalog column before a projection label.
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT 1 AS id, (to_jsonb(v.*)->>'id')::bigint AS k FROM app.view_people p
  GROUP BY k HAVING count(*) >= 1
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT 1 AS id, (to_jsonb(v.*)->>'id')::bigint AS k FROM no_alias_columns p
  GROUP BY k HAVING count(*) >= 1
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT count(*) AS id, (to_jsonb(v.*)->>'id')::bigint AS k FROM app.view_people p
  GROUP BY k
) d USING (id);

-- The ON predicate determines whether a later lateral argument is null.
SELECT to_jsonb(v.*) FROM view_people v
LEFT JOIN (VALUES (1)) p(k) ON p.k = v.id
JOIN LATERAL (SELECT CASE WHEN p.k IS NULL THEN 2 ELSE p.k END AS id) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v
LEFT JOIN (VALUES (1)) p(k) ON TRUE
JOIN LATERAL (SELECT CASE WHEN p.k IS NULL THEN 2 ELSE p.k END AS id) d USING (id);

-- A previous merged ID survives a NATURAL join when the right input lacks ID.
SELECT to_jsonb(v.*) FROM view_people v
LEFT JOIN (VALUES (0)) p(id) USING (id)
NATURAL RIGHT JOIN no_alias_columns t
JOIN (VALUES (1)) q(id) USING (id);
SELECT to_jsonb(v.*) FROM view_people v
LEFT JOIN (VALUES (0)) p(id) USING (id)
NATURAL RIGHT JOIN public.v t
JOIN (VALUES (1)) q(id) USING (id);
SELECT to_jsonb(v.*) FROM view_people v
LEFT JOIN (VALUES (0)) p(id) USING (id)
NATURAL RIGHT JOIN (VALUES (1)) t(id)
JOIN (VALUES (1)) q(id) USING (id);

-- A joined output keeps the null extension status of its individual columns.
SELECT to_jsonb(v.*) FROM view_people v JOIN (
  (VALUES (1)) p(id) LEFT JOIN (VALUES (2)) q(n) ON false
) j ON v.id = COALESCE(j.id, 0);
SELECT to_jsonb(v.*) FROM view_people v JOIN (
  (VALUES (1)) p(id) LEFT JOIN (VALUES (2)) q(n) ON false
) j ON v.id = COALESCE(j.n, 0);

-- An unaliased physical input can be named with its schema after a join.
SELECT to_jsonb(v.*) FROM view_people v
LEFT JOIN notes ON notes.id = v.id WHERE v.id = COALESCE(public.notes.id, 1);
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN notes WHERE v.id = COALESCE(public.notes.id, 1);

-- A nearer nullable input can claim only its own schema-qualified name.
SELECT (
  SELECT to_jsonb(v.*) FROM view_people v
  LEFT JOIN notes ON notes.id = v.id
  WHERE v.id = COALESCE(app.notes.id, 1) LIMIT 1
) FROM app.notes;

SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS k) a
LEFT JOIN (VALUES (1, 1)) AS p(k, n) USING (k)
JOIN LATERAL (SELECT CASE WHEN p.n IS NULL THEN 2 ELSE 1 END AS id) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS k) a
NATURAL LEFT JOIN (VALUES (1, 1)) AS p(k, n)
JOIN LATERAL (SELECT CASE WHEN p.n IS NULL THEN 2 ELSE 1 END AS id) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (SELECT 1 AS k, to_jsonb(v.*) AS payload) a
LEFT JOIN (VALUES (1, 1)) AS p(k, n) USING (k)
JOIN LATERAL (SELECT CASE WHEN p.n IS NULL THEN 2 ELSE 1 END AS id) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL (SELECT 1 AS k, to_jsonb(v.*) AS payload) a
NATURAL LEFT JOIN (VALUES (1, 1)) AS p(k, n)
JOIN LATERAL (SELECT CASE WHEN p.n IS NULL THEN 2 ELSE 1 END AS id) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v CROSS JOIN right_peer
NATURAL LEFT JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS k, 1 AS n) p
JOIN LATERAL (SELECT CASE WHEN p.n IS NULL THEN 2 ELSE 1 END AS id) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v CROSS JOIN no_alias_columns
NATURAL LEFT JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS k, 1 AS n) p
JOIN LATERAL (SELECT CASE WHEN p.n IS NULL THEN 2 ELSE 1 END AS id) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
LEFT JOIN ((VALUES (1)) p(k) JOIN (VALUES (1)) q(k) USING (k)) j ON v.id = j.k
JOIN LATERAL (SELECT CASE WHEN k IS NULL THEN 2 ELSE k END AS id) d USING (id);

SELECT to_jsonb(v.*)
FROM view_people v
LEFT JOIN ((VALUES (1)) p(k) JOIN (VALUES (1)) q(k) USING (k)) j ON true
JOIN LATERAL (SELECT CASE WHEN k IS NULL THEN 2 ELSE k END AS id) d USING (id);

SELECT to_jsonb(v.*)
FROM ((VALUES (1)) p(k) JOIN (VALUES (1)) q(k) USING (k)) j
RIGHT JOIN view_people v ON v.id = j.k
JOIN LATERAL (SELECT CASE WHEN k IS NULL THEN 2 ELSE k END AS id) d USING (id);

SELECT to_jsonb(v.*)
FROM ((VALUES (1)) p(k) JOIN (VALUES (1)) q(k) USING (k)) j
RIGHT JOIN view_people v ON true
JOIN LATERAL (SELECT CASE WHEN k IS NULL THEN 2 ELSE k END AS id) d USING (id);
