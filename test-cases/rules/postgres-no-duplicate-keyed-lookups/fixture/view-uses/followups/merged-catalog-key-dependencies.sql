SELECT pg_catalog.to_jsonb(v.*)
FROM (view_people v CROSS JOIN no_alias_columns n)
LEFT JOIN (VALUES (1)) p(id) USING (id) AS u
WHERE u.id = 1 AND id = 1;

SELECT pg_catalog.to_jsonb(v.*)
FROM (view_people v(id, k) CROSS JOIN no_alias_columns n)
LEFT JOIN (VALUES (1)) p(id) USING (id) AS u
CROSS JOIN LATERAL (SELECT k AS lookup FROM no_alias_columns x) d
WHERE u.id = d.lookup;

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v LEFT JOIN (VALUES (1)) p(id) USING (id) AS u
WHERE u.id = COALESCE(p.id, 0);
