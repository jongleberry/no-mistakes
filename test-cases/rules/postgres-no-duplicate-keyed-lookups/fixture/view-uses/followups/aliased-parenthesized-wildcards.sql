SELECT pg_catalog.to_jsonb(v.*), (n.*) AS ignored_alias
FROM view_people v CROSS JOIN notes n
WHERE v.id = 1
ORDER BY display_name;

SELECT pg_catalog.to_jsonb(v.*), n.display_name AS sort_label
FROM view_people v CROSS JOIN notes n
WHERE v.id = 1
ORDER BY sort_label;
