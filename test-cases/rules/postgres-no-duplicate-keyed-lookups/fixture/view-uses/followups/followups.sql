-- #5172: DISTINCT ON resolves a bare output alias before an input.
SELECT DISTINCT ON (v) to_jsonb(v.*) AS v
FROM (VALUES (1)) n(owner_id) JOIN view_people v ON v.id = n.owner_id;
SELECT DISTINCT ON (v.display_name) to_jsonb(v.*) AS v
FROM (VALUES (1)) n(owner_id) JOIN view_people v ON v.id = n.owner_id;

-- Both USING columns read the view. The quoted column retains its case.
SELECT to_jsonb(v.*) FROM (VALUES (1, 'A')) n(id, display_name)
JOIN view_people v USING (id, display_name);
SELECT to_jsonb(v.*) FROM (VALUES (1, 'A')) n(id, "DisplayName")
JOIN view_quoted v USING (id, "DisplayName");
SELECT to_jsonb(v.*) FROM (VALUES (1)) x(owner_id)
JOIN view_quoted v ON v.id = x.owner_id
JOIN (VALUES ('A')) n("DisplayName") USING ("DisplayName");

-- USING aliases expose just the merged columns and attribute them to the source operand.
SELECT to_jsonb(v.*), j.id FROM view_people v
LEFT JOIN (VALUES (1)) n(id) USING (id) AS j WHERE v.id = 1;
SELECT to_jsonb(v.*), to_jsonb(j) FROM view_people v
JOIN (VALUES (1, 'A')) n(id, display_name) USING (id, display_name) AS j;

SELECT to_jsonb(v)
FROM view_people v JOIN LATERAL (VALUES (1) UNION ALL SELECT 2) n(dummy) ON v.id = 1;
SELECT to_jsonb(v.*) FROM view_people v LEFT JOIN (VALUES (1)) n(id) ON v.id = n.id;
SELECT to_jsonb(v.*) FROM (VALUES (1)) n(id) LEFT JOIN view_people v ON v.id = n.id;
SELECT to_jsonb(v.*) FROM view_people v FULL JOIN (VALUES (1)) n(id) ON v.id = n.id;
SELECT to_jsonb(v.*) FROM view_people v NATURAL LEFT JOIN (VALUES (1)) n(id);

SELECT n.*, to_jsonb(v.*)
FROM notes n JOIN view_people v ON v.id = n.owner_id ORDER BY display_name;
SELECT n.*, to_jsonb(v.*)
FROM notes n JOIN view_people v ON v.id = n.owner_id ORDER BY v.display_name;

-- #5153: ID proof follows the side constrained by the join or filter.
SELECT to_jsonb(v.*) FROM view_people v NATURAL JOIN (VALUES (1)) n(id);
SELECT to_jsonb(v.*) FROM view_people v NATURAL JOIN (VALUES ('A')) n(display_name);
SELECT to_jsonb(v.*) FROM view_people v CROSS JOIN (VALUES (1)) n(dummy)
JOIN (VALUES (2)) p(id) ON v.id = p.id;
SELECT to_jsonb(v.*) FROM view_people v CROSS JOIN (VALUES (1)) n(dummy)
JOIN (VALUES (2)) p(id) USING (id);
SELECT p.embedded FROM
  (view_people v CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS embedded) p) j
  CROSS JOIN LATERAL (SELECT j.embedded) p
WHERE j.id = 1;
SELECT to_jsonb(view_people.*) FROM view_people
JOIN (VALUES (1)) n(dummy) ON view_people.id = public.view_people.id;
SELECT to_jsonb(v.*) FROM view_people v JOIN notes n ON v.id = COALESCE(n.id, 1);
SELECT to_jsonb(v.*) FROM view_people v JOIN no_alias_columns n ON id = n.owner_id;
SELECT to_jsonb(v.*) FROM view_people v JOIN (VALUES (1)) n(owner_id) ON id = n.owner_id;

-- Resolve input columns before bare row aliases, including across query levels.
SELECT to_jsonb(v), to_jsonb(w.*)
FROM view_people v JOIN view_alias_columns w ON v.id = w.id WHERE w.id = 1;
SELECT to_jsonb(v.*), (SELECT display_name FROM no_alias_columns display_name LIMIT 1)
FROM (VALUES (1)) n(owner_id) JOIN view_people v ON v.id = n.owner_id;
SELECT to_jsonb(v.*), (SELECT v FROM unknown_notes n LIMIT 1)
FROM (VALUES (1)) n(owner_id) JOIN view_people v ON v.id = n.owner_id;
SELECT to_jsonb(v.*) FROM view_people v
JOIN LATERAL (VALUES (1) ORDER BY display_name) n(dummy) ON v.id = 1;
SELECT to_jsonb(v.*) FROM view_people v
JOIN LATERAL (VALUES (1) ORDER BY column1) n(dummy) ON v.id = 1;
SELECT to_jsonb(v.*), (SELECT j FROM (view_people w
  CROSS JOIN LATERAL (SELECT to_jsonb(w.*) AS embedded) p) j WHERE j.id = 1)
FROM (VALUES (1, 'A')) n(owner_id, j) JOIN view_people v ON v.id = n.owner_id;

-- Nested right-side USING must account for the merged non-ID column.
SELECT p.embedded FROM (VALUES (1, 'A')) n(id, display_name)
JOIN (view_people v CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS embedded) p)
USING (id, display_name) WHERE v.id = 1;
SELECT p.embedded FROM (VALUES (1)) n(id)
LEFT JOIN (view_people v CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS embedded) p)
USING (id);

-- PostgreSQL flattens a parenthesized GROUP BY list.
SELECT to_jsonb(v.*) AS whole, 1 AS tag FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id GROUP BY (whole, tag);

-- Each implicit label belongs to the projected expression.
SELECT to_jsonb(v.*), CASE WHEN true THEN CAST('1' AS bit) ELSE CAST('0' AS bit) END
FROM (VALUES (1)) n(owner_id) JOIN view_labels v ON v.id = n.owner_id ORDER BY "case";
SELECT to_jsonb(v.*), (ROW(1, 2)).f1
FROM (VALUES (1)) n(owner_id) JOIN view_labels v ON v.id = n.owner_id ORDER BY f1;
SELECT to_jsonb(v.*), (SELECT * FROM (SELECT 1 AS score) i)
FROM (VALUES (1)) n(owner_id) JOIN view_labels v ON v.id = n.owner_id ORDER BY score;
SELECT to_jsonb(v.*), 'x'::text COLLATE "C"
FROM (VALUES (1)) n(owner_id) JOIN view_labels v ON v.id = n.owner_id ORDER BY text;
SELECT to_jsonb(v) FROM view_people v JOIN (SELECT ('x' COLLATE "C")) n ON v.id = 1;
-- A label whose spelling is unknown to the analyzer can shadow a row alias.
SELECT to_jsonb("extract") FROM view_people "extract"
JOIN (SELECT EXTRACT(YEAR FROM DATE '2001-01-01')) n ON "extract".id = 1;
SELECT to_jsonb(v.*), j.id FROM (VALUES (1)) n(id)
LEFT JOIN view_people v USING (id) AS j;
SELECT to_jsonb(v.*), j.id FROM view_people v
RIGHT JOIN (VALUES (1)) n(id) USING (id) AS j;
SELECT to_jsonb(v.*), j.id FROM (VALUES (1)) n(id)
RIGHT JOIN view_people v USING (id) AS j WHERE v.id = 1;
SELECT to_jsonb(v.*), to_jsonb(j) FROM view_people v
LEFT JOIN (VALUES (1)) n(id) USING (id) AS j WHERE v.id = 1;
SELECT to_jsonb(v.*), to_jsonb(j.*) FROM view_people v
LEFT JOIN (VALUES (1)) n(id) USING (id) AS j WHERE v.id = 1;
SELECT to_jsonb(v.*) FROM view_people v
LEFT JOIN (VALUES (1)) n(id) ON v.id = n.id WHERE v.id = 1;
SELECT to_jsonb(v.*), (ROW(ARRAY[1, 2], 3)).f1[1]
FROM (VALUES (1)) n(owner_id) JOIN view_labels v ON v.id = n.owner_id ORDER BY f1;
SELECT to_jsonb(v.*), (SELECT v FROM no_alias_columns n LIMIT 1)
FROM (VALUES (1)) n(owner_id) JOIN view_people v ON v.id = n.owner_id;

-- Catalog layout proves where an ID exposed by a join output comes from.
SELECT j.embedded FROM (view_people v CROSS JOIN no_alias_columns n
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS embedded) p) j
CROSS JOIN (VALUES (1)) x(dummy) WHERE j.id = 1;
SELECT j.embedded FROM (view_people v CROSS JOIN unknown_notes n
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS embedded) p) j
CROSS JOIN (VALUES (1)) x(dummy) WHERE j.id = 1;
SELECT j.embedded FROM (view_people v
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS embedded) p) j(person_id)
CROSS JOIN (VALUES (1)) x(dummy) WHERE j.person_id = 1;

SELECT to_jsonb(v.*) FROM view_people v CROSS JOIN no_alias_columns n
JOIN (VALUES (1)) x(id) USING (id);
SELECT to_jsonb(v.*), j.id FROM view_people v CROSS JOIN no_alias_columns n
LEFT JOIN (VALUES (1)) x(id) USING (id) AS j WHERE v.id = 1;
SELECT to_jsonb(v.*) FROM view_people v CROSS JOIN no_alias_columns n
JOIN (VALUES ('A')) x(display_name) USING (display_name) WHERE v.id = 1;
SELECT to_jsonb(v.*) FROM view_people v CROSS JOIN (VALUES (1, 'a')) n(owner_id, tag)
JOIN (VALUES (1, 'a')) x(id, tag) USING (id, tag);

SELECT to_jsonb(v.*) FROM view_without_id v JOIN notes n ON id = n.owner_id;
SELECT to_jsonb(v.*) FROM view_people v JOIN unknown_notes n ON id = n.owner_id;
SELECT to_jsonb(v.*) FROM view_people v JOIN unknown_notes n ON id = n.owner_id WHERE v.id = 1;
SELECT to_jsonb(p.*) FROM view_people p NATURAL JOIN v key_only;
SELECT to_jsonb(v.*) FROM view_people v NATURAL JOIN no_alias_columns n;
SELECT to_jsonb(v.*) FROM view_people v NATURAL JOIN unknown_notes n;
SELECT to_jsonb(v.*) FROM view_without_id v NATURAL JOIN (VALUES (1)) x(id);

-- A wildcard may expand a renamed, schema-qualified or USING output.
SELECT n.*, to_jsonb(v.*) FROM notes n(note_id, owner_id, display_name)
JOIN view_people v ON v.id = n.owner_id ORDER BY display_name;
SELECT public.notes.*, to_jsonb(v.*) FROM public.notes
JOIN view_people v ON v.id = public.notes.owner_id ORDER BY display_name;
SELECT j.*, to_jsonb(v.*) FROM view_people v
LEFT JOIN (VALUES (1)) n(id) USING (id) AS j WHERE v.id = 1 ORDER BY id;
SELECT DISTINCT ON (v) n.*, to_jsonb(v.*) FROM alias_columns n
JOIN view_people v ON v.id = n.owner_id;

-- A merged ID on the preserved side and a lateral projection retain the same row's ID.
SELECT to_jsonb(v.*) FROM view_people v
LEFT JOIN (VALUES (1)) p(id) USING (id) AS u WHERE v.id = u.id;
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS k) d
WHERE v.id = COALESCE(d.k, 0);
SELECT to_jsonb(v.*) FROM view_people v CROSS JOIN (VALUES (1)) n(dummy)
WHERE v.id = COALESCE($1, 0);
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN LATERAL (SELECT 1 AS k) d WHERE v.id = 1;

-- Bare ID resolves through an aliased join only when other visible inputs cannot claim it.
SELECT j.embedded FROM (view_people v CROSS JOIN no_alias_columns n
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS embedded) p) j
CROSS JOIN (VALUES (1)) x(dummy) WHERE id = 1;
SELECT j.embedded FROM (view_people v CROSS JOIN no_alias_columns n
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS embedded) p) j
CROSS JOIN unknown_notes x WHERE id = 1;

-- Only source rows matched by MERGE ON can use it as the ID equality.
MERGE INTO merge_payloads p USING view_people v ON id = 1
WHEN NOT MATCHED THEN INSERT (payload) VALUES (to_jsonb(v.*));
MERGE INTO merge_payloads p USING view_people v ON id = 1
WHEN MATCHED THEN UPDATE SET payload = to_jsonb(v.*)
WHEN NOT MATCHED THEN DO NOTHING;

-- An outer schema-qualified peer can have the same short name as the local view.
SELECT (SELECT to_jsonb(view_people.*) FROM view_people WHERE id = app.view_people.k)
FROM app.view_people;
SELECT (SELECT to_jsonb(view_people.*) FROM view_people WHERE id = public.view_people.id)
FROM public.view_people;

-- The left join exposes the view's ID to the later USING constraint.
SELECT to_jsonb(v.*) FROM view_people v
LEFT JOIN (VALUES (1)) p(id) USING (id)
JOIN (VALUES (1)) q(id) USING (id);
SELECT to_jsonb(v.*) FROM view_people v
LEFT JOIN (VALUES (1)) p(id) USING (id);

-- Resolve qualified references before treating field names as output labels.
SELECT to_jsonb(v.*), v.payload[1] FROM view_payload v
CROSS JOIN (VALUES (1)) d(v) WHERE v.id = 1;
SELECT to_jsonb(v.*), (ARRAY[1, 2])[v.id] FROM view_payload v
CROSS JOIN (VALUES (1)) d(v) WHERE v.id = 1;

-- A lateral input is independent when its expressions read constants or other rows.
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN unnest(ARRAY[1, 2]) AS k(id) WHERE v.id = k.id;
SELECT to_jsonb(v.*) FROM view_people v CROSS JOIN no_alias_columns n
CROSS JOIN unnest(ARRAY[n.owner_id]) AS k(id) WHERE v.id = k.id;
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN LATERAL (SELECT 1 AS id) k WHERE v.id = COALESCE(k.id, 0);
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN unnest(ARRAY[(to_jsonb(v.*)->>'id')::int]) AS k(id) WHERE v.id = k.id;
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN LATERAL (SELECT v.*) k WHERE v.id = k.id;
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS id) a
CROSS JOIN LATERAL (SELECT a.id) b WHERE v.id = b.id;
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN ((VALUES (1)) n(dummy) CROSS JOIN LATERAL
  (SELECT (to_jsonb(v.*)->>'id')::int AS lookup_id) p) j
WHERE v.id = j.lookup_id;
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN ((VALUES (1)) n(dummy) CROSS JOIN LATERAL (SELECT 1 AS lookup_id) p) j
WHERE v.id = j.lookup_id;
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN LATERAL (SELECT v.id FROM (VALUES (1)) v(id)) k WHERE v.id = k.id;

MERGE INTO merge_payloads p USING view_people v ON id = 1
WHEN MATCHED THEN UPDATE SET payload = to_jsonb(v.*)
WHEN NOT MATCHED THEN INSERT (payload) VALUES ('{}'::jsonb);
