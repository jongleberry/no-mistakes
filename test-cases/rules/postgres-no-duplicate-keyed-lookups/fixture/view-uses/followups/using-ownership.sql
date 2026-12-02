SELECT merged.id FROM view_people v CROSS JOIN no_alias_columns n
LEFT JOIN (VALUES (1)) p(id) USING (id) AS merged;
