-- A joined qualifier can expose an independent key column and the view ID.
SELECT j.payload
FROM (
  view_people v CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload, 1 AS lookup_id) r
) j CROSS JOIN (VALUES (0)) anchor(x)
WHERE j.id = j.lookup_id;
SELECT j.payload
FROM (
  view_people v CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload, 1 AS lookup_id) r
) j CROSS JOIN (VALUES (0)) anchor(x)
WHERE j.id = j.id;
SELECT j.payload
FROM (
  view_people v CROSS JOIN LATERAL (
    SELECT to_jsonb(v.*) AS payload, (to_jsonb(v.*)->>'id')::bigint AS lookup_id
  ) r
) j CROSS JOIN (VALUES (0)) anchor(x)
WHERE j.id = j.lookup_id;

-- The preserved right operand can choose which merged key values are emitted.
SELECT to_jsonb(v.*) FROM view_people v,
  (VALUES (0)) l(k)
  NATURAL RIGHT JOIN (
    right_peer p CROSS JOIN LATERAL (
      SELECT 1 AS marker WHERE p.owner_id = ((SELECT to_jsonb(v.*))->>'id')::bigint
    ) f
  )
  CROSS JOIN LATERAL (SELECT k AS id) d
WHERE v.id = d.id;
SELECT to_jsonb(v.*) FROM view_people v,
  (VALUES (0)) l(k)
  NATURAL RIGHT JOIN (
    right_peer p CROSS JOIN LATERAL (SELECT 1 AS marker WHERE p.owner_id > 0) f
  )
  CROSS JOIN LATERAL (SELECT k AS id) d
WHERE v.id = d.id;
SELECT to_jsonb(v.*) FROM view_people v,
  (VALUES (0)) l(k)
  NATURAL RIGHT JOIN (
    no_alias_columns p CROSS JOIN LATERAL (
      SELECT 1 AS marker WHERE p.owner_id = ((SELECT to_jsonb(v.*))->>'id')::bigint
    ) f
  )
  CROSS JOIN LATERAL (SELECT k AS id) d
WHERE v.id = d.id;

-- Parentheses preserve wildcard expansion, while ROW constructs one output.
SELECT to_jsonb(v.*) FROM view_people v(id, column2, enabled)
CROSS JOIN (VALUES (1, 2)) p(a, b)
WHERE v.id = 1 AND EXISTS (VALUES ((p.*)) ORDER BY column2);
SELECT to_jsonb(v.*) FROM view_people v(id, column2, enabled)
CROSS JOIN (VALUES (1, 2)) p(a, b)
WHERE v.id = 1 AND EXISTS (VALUES (ROW(p.*)) ORDER BY column2);

-- VALUES sort fallback reads only the columns exposed by a USING alias.
SELECT to_jsonb(v.*) FROM (view_people v CROSS JOIN no_alias_columns p)
JOIN (VALUES (1)) q(owner_id) USING (owner_id) AS column2
CROSS JOIN app.view_people w
WHERE v.id = 1 AND EXISTS (VALUES (w.*) ORDER BY column2);
SELECT to_jsonb(v.*) FROM (view_people v CROSS JOIN no_alias_columns p)
JOIN (VALUES (1)) q(id) USING (id) AS column2
CROSS JOIN app.view_people w
WHERE v.id = 1 AND EXISTS (VALUES (w.*) ORDER BY column2);
