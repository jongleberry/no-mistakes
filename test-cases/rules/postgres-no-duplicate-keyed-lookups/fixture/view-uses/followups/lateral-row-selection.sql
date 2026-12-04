-- The retained USING column depends on the view before individual lateral inputs.
SELECT to_jsonb(v.*) FROM view_people v LEFT JOIN (VALUES (0)) p(id) USING (id)
JOIN LATERAL (SELECT id AS k) d ON v.id = d.k;

-- Sort aliases and ordinals can select the current view ID from otherwise independent values.
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.k AS id, p.k = (to_jsonb(v.*)->>'id')::int AS pick
  FROM (VALUES (1), (2)) p(k) ORDER BY pick DESC LIMIT 1
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.k AS id, p.k = (to_jsonb(v.*)->>'id')::int AS pick
  FROM (VALUES (1), (2)) p(k) ORDER BY 2 DESC FETCH FIRST 1 ROW ONLY
) d USING (id);

-- A cross join alias exposes dependencies of the selected column.
SELECT to_jsonb(v.*) FROM view_people v JOIN (
  LATERAL (SELECT 1 AS id, to_jsonb(v.*) AS payload) d CROSS JOIN (VALUES (0)) p(n)
) j USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN (
  LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS id) d CROSS JOIN (VALUES (0)) p(n)
) j USING (id);

-- A known local whole-row alias can supply an independent key.
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT (to_jsonb(p)->>'n')::int AS id FROM (VALUES (1)) p(n)
) d USING (id);

-- Only the preserved side supplies a derived merged value in a LEFT JOIN.
SELECT to_jsonb(v.*) FROM view_people v CROSS JOIN (VALUES (1)) p(k)
LEFT JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS k) q USING (k)
JOIN LATERAL (SELECT k AS id) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS k) p
LEFT JOIN (VALUES (1)) q(k) USING (k)
JOIN LATERAL (SELECT k AS id) d USING (id);

-- A set-returning output can suppress candidate key rows.
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.k AS id, generate_series(1, CASE WHEN p.k = (to_jsonb(v.*)->>'id')::int THEN 1 ELSE 0 END) AS payload
  FROM (VALUES (1), (2)) p(k)
) d USING (id);

-- Duplicate elimination can shift an offset to a different key.
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT DISTINCT p.k AS id, CASE WHEN (to_jsonb(v.*)->>'id')::int = 1 THEN p.n ELSE 0 END AS payload
  FROM (VALUES (1, 1), (1, 2), (2, 3)) p(k, n) ORDER BY id OFFSET 1 LIMIT 1
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.k AS id, CASE WHEN (to_jsonb(v.*)->>'id')::int = 1 THEN p.n ELSE 0 END AS payload
  FROM (VALUES (1, 1), (1, 2), (2, 3)) p(k, n) ORDER BY id OFFSET 1 LIMIT 1
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN (VALUES (1)) p(k)
CROSS JOIN LATERAL (SELECT (to_jsonb(p)->>'k')::int AS id) d WHERE v.id = d.id;
SELECT to_jsonb(a.*) FROM view_alias_columns a
CROSS JOIN (VALUES (1)) v(k)
CROSS JOIN LATERAL (SELECT CASE WHEN to_jsonb(v) = to_jsonb('A'::text)
                                THEN 1 ELSE 2 END AS id) d WHERE a.id = d.id;

SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS k) q
LEFT JOIN (VALUES (0)) p(k) USING (k) AS u
JOIN LATERAL (SELECT u.k AS id) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN (VALUES (1)) p(k)
LEFT JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS k) q USING (k) AS u
JOIN LATERAL (SELECT u.k AS id) d USING (id);

SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN (VALUES (1)) p(k)
NATURAL LEFT JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS k) q
JOIN LATERAL (SELECT k AS id) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS k) q
NATURAL LEFT JOIN (VALUES (0)) p(k)
JOIN LATERAL (SELECT k AS id) d USING (id);

SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.k AS id, CASE WHEN (to_jsonb(v.*)->>'id')::int = 1 THEN p.n ELSE 0 END AS payload
  FROM (VALUES (1, 1), (1, 2), (2, 3)) p(k, n) GROUP BY 1, 2 ORDER BY id OFFSET 1 LIMIT 1
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.k AS id, CASE WHEN (to_jsonb(v.*)->>'id')::int = 1 THEN p.n ELSE 0 END AS payload
  FROM (VALUES (1, 1), (1, 2), (2, 3)) p(k, n) GROUP BY 1, 2 ORDER BY id
) d USING (id);

SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT DISTINCT ON ((1 = 1)) p.k AS id,
    CASE WHEN p.k = (to_jsonb(v.*)->>'id')::int THEN 0 ELSE p.n END AS payload
  FROM (VALUES (1, 1), (1, 2), (2, 3), (2, 4)) p(k, n)
  GROUP BY 1, 2 ORDER BY (1 = 1), count(*) DESC, id
) d USING (id);

SELECT to_jsonb(v.*) FROM view_people v CROSS JOIN LATERAL (
  SELECT 1 AS k GROUP BY k
) d WHERE v.id = d.k;
SELECT to_jsonb(v.*) FROM view_people v CROSS JOIN LATERAL (
  SELECT (to_jsonb(v.*)->>'id')::int AS k GROUP BY k
) d WHERE v.id = d.k;

SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.k AS id,
    CASE WHEN p.k = (to_jsonb(v.*)->>'id')::int THEN 0 ELSE p.n END AS payload
  FROM (VALUES (1, 1), (1, 2), (2, 3), (2, 4)) p(k, n)
  GROUP BY 1, 2 HAVING count(*) > 1
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.k AS id,
    CASE WHEN p.k = (to_jsonb(v.*)->>'id')::int THEN 0 ELSE p.n END AS payload
  FROM (VALUES (1, 1), (1, 2), (2, 3), (2, 4)) p(k, n)
  GROUP BY 1, payload HAVING count(*) > 1
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.k AS id, (to_jsonb(v.*)->>'id')::int AS payload
  FROM (VALUES (1, 1), (2, 2)) p(k, payload)
  GROUP BY 1, payload HAVING count(*) > 0
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.k AS id,
    CASE WHEN p.k = (to_jsonb(v.*)->>'id')::int THEN 0 ELSE p.n END AS payload
  FROM (VALUES (1, 1), (1, 2), (2, 3), (2, 4)) p(k, n)
  GROUP BY 1, payload HAVING TRUE
) d USING (id);

-- Visible columns take precedence over whole rows with the same name.
SELECT to_jsonb(x.*) FROM view_people AS x(id, p, enabled)
CROSS JOIN (VALUES (0)) p(n)
JOIN LATERAL (SELECT CASE WHEN to_jsonb(p) = to_jsonb('1'::text)
                          THEN 1 ELSE 2 END AS id) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN LATERAL (SELECT (to_jsonb(v.*)->>'id')::int AS p) q
JOIN LATERAL (SELECT p AS id FROM (VALUES (0)) p(n)) d USING (id);

-- Parenthesized filtering joins can select keys from otherwise independent rows.
SELECT to_jsonb(v.*) FROM view_people v JOIN (
  (LATERAL (SELECT to_jsonb(v.*) AS payload) q
   JOIN (VALUES (1), (2)) p(id) ON p.id = (q.payload->>'id')::int)
  CROSS JOIN (VALUES (0)) r(n)
) j USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN (
  (LATERAL (SELECT to_jsonb(v.*) AS payload) q
   CROSS JOIN (VALUES (1), (2)) p(id))
  CROSS JOIN (VALUES (0)) r(n)
) j USING (id);

-- Grouping sets can choose rows by a dependent projection referenced by ordinal.
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.k AS id,
    CASE WHEN p.k = (to_jsonb(v.*)->>'id')::int THEN 0 ELSE p.n END AS payload
  FROM (VALUES (1, 1), (1, 2), (2, 3), (2, 4)) p(k, n)
  GROUP BY GROUPING SETS ((1, 2)) HAVING count(*) > 1
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.k AS id,
    CASE WHEN p.k = (to_jsonb(v.*)->>'id')::int THEN 0 ELSE p.n END AS payload
  FROM (VALUES (1, 1), (1, 2), (2, 3), (2, 4)) p(k, n)
  GROUP BY GROUPING SETS ((1, payload)) HAVING TRUE
) d USING (id);

-- Grouping changes aggregate keys and leaves independent scalar keys intact.
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT count(*) AS id, CASE WHEN (to_jsonb(v.*)->>'id')::int = 2 THEN 0 ELSE p.n END AS bucket
  FROM (VALUES (1), (2)) p(n) GROUP BY 2
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT 1 AS id, CASE WHEN (to_jsonb(v.*)->>'id')::int = 2 THEN 0 ELSE p.n END AS bucket,
         count(*) AS group_size
  FROM (VALUES (1), (2)) p(n) GROUP BY bucket
) d USING (id);

-- A sort expression without a row selector can read the view without selecting its key.
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT 1 AS id, p.n + ((SELECT to_jsonb(v.*))->>'id')::int AS sort_key
  FROM (VALUES (1), (2)) p(n) ORDER BY sort_key
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT 1 AS id
  FROM (VALUES (1), (2)) p(n) ORDER BY p.n + ((SELECT to_jsonb(v.*))->>'id')::int
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.n AS id FROM (VALUES (1), (2)) p(n)
  ORDER BY p.n = ((SELECT to_jsonb(v.*))->>'id')::int DESC LIMIT 1
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.n AS id FROM (VALUES (1), (2)) p(n)
  ORDER BY pg_catalog.generate_series(1, CASE WHEN p.n = ((SELECT to_jsonb(v.*))->>'id')::int
                                             THEN 1 ELSE 0 END)
) d USING (id);

-- A field selector is part of a composite expression.
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN LATERAL (SELECT ((1, 2)).f1 AS id) d WHERE v.id = d.id;
SELECT to_jsonb(v.*) FROM view_people v
CROSS JOIN LATERAL (SELECT ((((SELECT to_jsonb(v.*))->>'id')::int, 2)).f1 AS id) d
WHERE v.id = d.id;

-- Window sort expressions and no-op row selectors preserve independent keys.
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT 1 AS id FROM (VALUES (1), (2)) p(n)
  ORDER BY row_number() OVER (ORDER BY p.n * ((SELECT to_jsonb(v.*))->>'id')::int)
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT 1 AS id, p.n + ((SELECT to_jsonb(v.*))->>'id')::int AS sort_key
  FROM (VALUES (1), (2)) p(n) ORDER BY sort_key LIMIT ALL OFFSET 0
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT p.n AS id FROM (VALUES (1), (2)) p(n)
  ORDER BY p.n = ((SELECT to_jsonb(v.*))->>'id')::int OFFSET 1
) d USING (id);
SELECT to_jsonb(v.*) FROM view_people v JOIN LATERAL (
  SELECT 1 AS id, p.n + ((SELECT to_jsonb(v.*))->>'id')::int AS sort_key
  FROM (VALUES (1), (2)) p(n) ORDER BY sort_key LIMIT NULL OFFSET NULL
) d USING (id);

-- An array argument uses the order of its subquery to select its first value.
SELECT to_jsonb(v.*) FROM view_people v
JOIN LATERAL unnest((ARRAY(SELECT n FROM (VALUES (1), (2)) p(n)
  ORDER BY n = ((SELECT to_jsonb(v.*))->>'id')::int DESC))[1:1]) AS d(id) USING (id);
SELECT to_jsonb(v.*) FROM view_people v
JOIN LATERAL unnest((ARRAY(SELECT n FROM (VALUES (1), (2)) p(n)
  ORDER BY n DESC))[1:1]) AS d(id) USING (id);
