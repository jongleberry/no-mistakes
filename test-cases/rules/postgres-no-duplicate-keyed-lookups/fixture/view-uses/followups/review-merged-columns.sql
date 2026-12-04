SELECT to_jsonb(v.*)
FROM view_ids v NATURAL FULL JOIN (VALUES (1)) p(id)
WHERE id = 1;
SELECT to_jsonb(v.*)
FROM view_ids v NATURAL FULL JOIN (VALUES (1)) p(id);

SELECT to_jsonb(v.*)
FROM view_ids v NATURAL JOIN (
    (VALUES (1)) a(k) CROSS JOIN (VALUES (0)) b(marker)
) j(id);

SELECT to_jsonb(v.*)
FROM no_alias_columns NATURAL LEFT JOIN (VALUES (0)) x(k)
CROSS JOIN view_ids v
JOIN (VALUES (1)) p(id) USING (id);

SELECT to_jsonb(v.*)
FROM view_ids v JOIN (
    (VALUES (1, 5)) p(id, k)
    LEFT JOIN (VALUES (5, 9)) q(k, n) USING (k)
) j ON v.id = COALESCE(j.id, 0);
SELECT to_jsonb(v.*)
FROM view_ids v JOIN (
    (VALUES (1, 5)) p(id, k)
    LEFT JOIN (VALUES (4, 9)) q(k, n) USING (k)
) j ON v.id = COALESCE(j.n, 0);

SELECT to_jsonb(j.*)
FROM (view_payload v CROSS JOIN (VALUES (0)) p(padding)) j
WHERE j.id = j.payload::bigint;
