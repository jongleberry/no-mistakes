-- A WHERE filter can constrain the retained ID of a left USING join.
SELECT to_jsonb(v.*) FROM view_people v
LEFT JOIN (VALUES (99)) p(id) USING (id) WHERE id = 1;
SELECT to_jsonb(v.*) FROM view_people v
LEFT JOIN (VALUES (99)) p(id) USING (id) AS u WHERE u.id = 1;
SELECT to_jsonb(v.*) FROM view_people v
LEFT JOIN (VALUES (99)) p(id) USING (id) WHERE v.id = 1;
SELECT to_jsonb(v.*) FROM view_people v
LEFT JOIN (VALUES (99)) p(id) USING (id) AS u WHERE v.id = u.id;
SELECT to_jsonb(v.*) FROM view_people v
FULL JOIN (VALUES (99)) p(id) USING (id) WHERE v.id = id;

-- The same merged ID is visible through parentheses and nested join aliases.
SELECT to_jsonb(v.*)
FROM (view_people v LEFT JOIN (VALUES (99)) p(id) USING (id))
JOIN (VALUES (1)) q(id) USING (id);
SELECT to_jsonb(v.*)
FROM (VALUES (1)) q(id) JOIN
  (view_people v LEFT JOIN (VALUES (99)) p(id) USING (id)) USING (id);
SELECT to_jsonb(j.*)
FROM (view_people v LEFT JOIN (VALUES (99)) p(id) USING (id)) j WHERE j.id = 1;
SELECT to_jsonb(j.*)
FROM (view_people v LEFT JOIN (VALUES (99)) p(id) USING (id)) j
WHERE j.id = j.id;
SELECT to_jsonb(v.*), id
FROM (view_people v LEFT JOIN (VALUES (99)) p(id) USING (id))
WHERE v.id = 1;

-- A renamed child join leaves the other operand's merged key visible.
SELECT j.payload
FROM (
  ((VALUES (0)) p(x) CROSS JOIN (VALUES (0)) q(y)) r(a, b)
  CROSS JOIN (view_people v LEFT JOIN (VALUES (99)) z(id) USING (id))
  CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) d
) j WHERE j.id = 1;
