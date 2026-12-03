SELECT to_jsonb(v.*)
FROM view_ids v FULL JOIN (VALUES (0::double precision)) p(id) USING (id)
WHERE id = 9007199254740992::double precision;

SELECT to_jsonb(v.*)
FROM view_ids v FULL JOIN (VALUES (0::bigint)) p(id) USING (id)
WHERE id = 9007199254740992::bigint;

SELECT to_jsonb(v.*)
FROM view_ids v LEFT JOIN (SELECT 0::real AS id) p USING (id) AS u
WHERE u.id = 16777216;

SELECT to_jsonb(v.*)
FROM view_ids v NATURAL FULL JOIN (SELECT 0::double precision AS id) p
WHERE id = 9007199254740992;

SELECT to_jsonb(v.*)
FROM view_ids v NATURAL FULL JOIN (SELECT 0::bigint AS id) p
WHERE id = 9007199254740992;
