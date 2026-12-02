-- Aliased join outputs keep their source column names and positional aliases.
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT count(*) AS id, (to_jsonb(v.*)->>'id')::bigint AS bucket
  FROM ((VALUES (1), (2)) p(bucket) CROSS JOIN (VALUES (0)) q(n)) j
  GROUP BY bucket
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT count(*) AS id, (to_jsonb(v.*)->>'id')::bigint AS bucket
  FROM ((VALUES (1), (2)) p(value) CROSS JOIN (VALUES (0)) q(n)) j(bucket)
  GROUP BY bucket
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT count(*) AS id, (to_jsonb(v.*)->>'id')::bigint AS bucket
  FROM ((VALUES (1), (2)) p(bucket) CROSS JOIN (VALUES (0)) q(n)) j(renamed)
  GROUP BY bucket
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT count(*) AS id, (to_jsonb(v.*)->>'id')::bigint AS bucket
  FROM ((VALUES (1), (2)) p(bucket) CROSS JOIN no_alias_columns q) j
  GROUP BY bucket
) d USING (id);

SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT count(*) AS id, (to_jsonb(v.*)->>'id')::bigint AS bucket
  FROM ((VALUES (1), (2)) p(bucket) CROSS JOIN no_alias_columns q) j(renamed)
  GROUP BY bucket
) d USING (id);

-- A NULL FETCH count is unbounded, while an omitted count means one.
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.n AS id FROM (VALUES (1), (2)) p(n)
  ORDER BY p.n = ((SELECT to_jsonb(v.*))->>'id')::bigint DESC
  FETCH FIRST NULL ROWS ONLY
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.n AS id FROM (VALUES (1), (2)) p(n)
  ORDER BY p.n = ((SELECT to_jsonb(v.*))->>'id')::bigint DESC
  FETCH FIRST ROW ONLY
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.n AS id FROM (VALUES (1), (2)) p(n)
  ORDER BY p.n = ((SELECT to_jsonb(v.*))->>'id')::bigint DESC
  OFFSET 1 FETCH FIRST (NULL::bigint) ROWS ONLY
) d USING (id);

-- A VALUES wildcard can come from the same peer that supplies the USING column.
SELECT to_jsonb(v.*)
FROM (view_people v CROSS JOIN no_alias_columns n)
JOIN (VALUES (1)) fixed(owner_id) USING (owner_id) AS column2
WHERE v.id = 1 AND EXISTS (VALUES (n.*) ORDER BY column2);
