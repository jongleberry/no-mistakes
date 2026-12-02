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
