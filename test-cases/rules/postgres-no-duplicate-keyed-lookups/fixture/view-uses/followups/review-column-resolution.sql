-- The VALUES sort name resolves to the second expanded catalog column.
SELECT to_jsonb(column2.*)
FROM view_people column2 CROSS JOIN alias_columns
WHERE column2.id = 1
  AND EXISTS (VALUES (public.alias_columns.*) ORDER BY column2);

-- A direct FROM item owns bare system columns even after a column alias.
SELECT to_jsonb(ctid)
FROM view_people AS ctid, notes AS n(x)
WHERE ctid.id = 1;
SELECT to_jsonb(ctid.*)
FROM view_people AS ctid, notes AS n(x)
WHERE ctid.id = 1;
SELECT to_jsonb(ctid)
FROM view_people AS ctid CROSS JOIN notes AS n(x)
WHERE ctid.id = 1;

-- Only the peer supplies the merged key column.
SELECT to_jsonb(v.*)
FROM (view_ids v CROSS JOIN right_peer p)
JOIN (VALUES (1)) fixed(k) USING (k) AS u
WHERE v.id = u.k;

-- The wildcard exposes a payload without making the constant key depend on it.
SELECT d.payload
FROM view_people v
CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) r
CROSS JOIN LATERAL (SELECT r.*, 1 AS lookup_id) d
WHERE v.id = d.lookup_id;
SELECT d.payload
FROM view_people v
CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) r
CROSS JOIN LATERAL (SELECT r.*, (r.payload->>'id')::bigint AS lookup_id) d
WHERE v.id = d.lookup_id;

-- The physical alias names a key independent of the lateral payload.
SELECT to_jsonb(v.*)
FROM view_people v JOIN (
  no_alias_columns AS p(id)
  CROSS JOIN LATERAL (SELECT pg_catalog.to_jsonb(v.*) AS payload) q
) j USING (id);
SELECT to_jsonb(v.*)
FROM view_people v JOIN (
  no_alias_columns AS p(id)
  CROSS JOIN LATERAL (
    SELECT pg_catalog.to_jsonb(v.*) AS payload WHERE to_jsonb(v.*) IS NOT NULL
  ) q
) j USING (id);

-- Each spelling sorts by the dependent second output before choosing one row.
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.n AS id, ((to_jsonb(v.*)->>'id')::bigint = p.n)::int AS pick
  FROM (VALUES (1), (2)) p(n) ORDER BY 2 DESC LIMIT 1
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.n AS id, ((to_jsonb(v.*)->>'id')::bigint = p.n)::int AS pick
  FROM (VALUES (1), (2)) p(n) ORDER BY 0_2 DESC LIMIT 1
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.n AS id, ((to_jsonb(v.*)->>'id')::bigint = p.n)::int AS pick
  FROM (VALUES (1), (2)) p(n) ORDER BY 0x2 DESC LIMIT 1
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.n AS id, ((to_jsonb(v.*)->>'id')::bigint = p.n)::int AS pick
  FROM (VALUES (1), (2)) p(n) ORDER BY 0o2 DESC LIMIT 1
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.n AS id, ((to_jsonb(v.*)->>'id')::bigint = p.n)::int AS pick
  FROM (VALUES (1), (2)) p(n) ORDER BY 0b10 DESC LIMIT 1
) d USING (id);
