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
