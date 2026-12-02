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
