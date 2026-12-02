-- The later USING key constrains the preserved view only if it supplies the natural key.
SELECT to_jsonb(v.*) FROM view_people v NATURAL LEFT JOIN (VALUES (99)) p(id)
JOIN (VALUES (1)) q(id) USING (id);
SELECT to_jsonb(v.*) FROM view_without_id v NATURAL LEFT JOIN (VALUES (99)) p(id)
JOIN (VALUES (99)) q(id) USING (id);
SELECT to_jsonb(v.*) FROM (VALUES (99)) p(id) NATURAL RIGHT JOIN view_people v
JOIN (VALUES (1)) q(id) USING (id);
SELECT to_jsonb(v.*) FROM (VALUES (99)) p(id) NATURAL RIGHT JOIN view_without_id v
JOIN (VALUES (99)) q(id) USING (id);
SELECT to_jsonb(v.*) FROM view_people v NATURAL LEFT JOIN (VALUES (99)) p(id);

SELECT to_jsonb(people.*) FROM view_people people NATURAL LEFT JOIN v p WHERE id = 1;
SELECT to_jsonb(people.*) FROM view_people people NATURAL LEFT JOIN v p;
SELECT to_jsonb(people.*) FROM v p NATURAL RIGHT JOIN view_people people WHERE id = 1;
SELECT to_jsonb(people.*) FROM view_people people NATURAL LEFT JOIN no_alias_columns p WHERE id = 1;

SELECT to_jsonb(v.*) FROM view_ids v NATURAL JOIN no_alias_columns p(id);
SELECT to_jsonb(v.*) FROM view_ids v NATURAL JOIN no_alias_columns p(owner_id);
SELECT to_jsonb(v.*) FROM view_people v(id) JOIN (VALUES (1)) p(id) USING (id);
SELECT to_jsonb(v.*) FROM view_people v(label, id) JOIN (VALUES ('A')) p(id) USING (id);

-- An unrelated candidate for NATURAL ownership does not displace a confirmed output.
SELECT to_jsonb(v.*)
FROM (view_people v LEFT JOIN (VALUES (0)) p(id) USING (id))
CROSS JOIN (no_alias_columns t NATURAL LEFT JOIN (VALUES (0)) q(x)) WHERE id = 1;

-- The explicitly renamed peer supplies no ID when the catalog confirms its layout.
SELECT to_jsonb(v.*) FROM (view_people v CROSS JOIN notes p(other_id))
JOIN (VALUES (1)) d(id) USING (id);
