SELECT to_jsonb(v)
FROM view_people v CROSS JOIN (
    WITH c(score) AS (VALUES (1))
    SELECT (SELECT c.* FROM c)
) d WHERE v.id = 1;

SELECT to_jsonb(view_ids.*)
FROM view_ids CROSS JOIN (VALUES (0)) p(x)
WHERE public.view_ids.id = 1;
SELECT to_jsonb(v.*)
FROM view_ids v CROSS JOIN other.view_ids
WHERE other.view_ids.id = 1;

SELECT to_jsonb(v.*)
FROM view_ids v JOIN LATERAL ((
  SELECT 1 AS id, pg_catalog.row_number() OVER w AS payload
  WINDOW w AS (ORDER BY (SELECT (to_jsonb(v.*)->>'id')::bigint))
)) d USING (id);
SELECT to_jsonb(v.*)
FROM view_ids v JOIN LATERAL ((
  SELECT pg_catalog.row_number() OVER w AS id
  FROM (VALUES (0), (1)) p(n)
  WINDOW w AS (ORDER BY p.n = (SELECT (to_jsonb(v.*)->>'id')::bigint))
)) d USING (id);

SELECT to_jsonb(v.*)
FROM (view_ids v CROSS JOIN right_peer p)
LEFT JOIN (VALUES (1)) fixed(k) USING (k)
CROSS JOIN LATERAL (SELECT k AS lookup_id) d
WHERE v.id = d.lookup_id;

SELECT pg_catalog.to_jsonb(v.*)
FROM view_people v
JOIN (
    (SELECT * FROM (VALUES (1)) t(n)) p(id)
    CROSS JOIN LATERAL (SELECT pg_catalog.to_jsonb(v.*) AS payload) q
) j USING (id);

SELECT to_jsonb(v.*)
FROM view_ids v JOIN LATERAL (
  (SELECT DISTINCT p.k AS id,
          CASE WHEN (SELECT (to_jsonb(v.*)->>'id')::bigint) = 1 THEN p.n ELSE 0 END AS payload
   FROM (VALUES (1, 1), (1, 2), (2, 3)) p(k, n))
  ORDER BY id OFFSET 1 LIMIT 1
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_ids v JOIN LATERAL (
  (SELECT p.k AS id, p.k = (SELECT (to_jsonb(v.*)->>'id')::bigint) AS pick
   FROM (VALUES (1), (2)) p(k) ORDER BY pick DESC)
  LIMIT 1
) d USING (id);
SELECT to_jsonb(v.*)
FROM view_ids v JOIN LATERAL (
  SELECT p.k AS id, p.k = (SELECT (to_jsonb(v.*)->>'id')::bigint) AS pick
  FROM (VALUES (1), (2)) p(k) ORDER BY pick DESC LIMIT 1
) d USING (id);

SELECT to_jsonb(v.*)
FROM view_ids v NATURAL FULL JOIN (VALUES (1)) p(id)
CROSS JOIN LATERAL (SELECT id AS lookup_id) d
WHERE v.id = COALESCE(d.lookup_id, 0);

SELECT to_jsonb(v.*), public.notes.*
FROM view_people v CROSS JOIN notes
WHERE v.id = 1
ORDER BY display_name;

SELECT DISTINCT ON (payload) j.*, to_jsonb(v.*)
FROM view_payload v
CROSS JOIN (merge_payloads p CROSS JOIN (VALUES (0)) z(x)) j(renamed_payload)
WHERE v.id = 1;
SELECT DISTINCT ON (payload) j.*, to_jsonb(v.*)
FROM view_payload v
CROSS JOIN (merge_payloads p CROSS JOIN (VALUES (0)) z(x)) j
WHERE v.id = 1;
