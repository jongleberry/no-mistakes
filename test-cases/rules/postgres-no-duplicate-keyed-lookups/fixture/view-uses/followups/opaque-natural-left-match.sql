SELECT to_jsonb(v.*)
FROM view_people v,
     notes n
     NATURAL LEFT JOIN LATERAL (
         SELECT (to_jsonb(v.*)->>'id')::int AS k, 1 AS marker
     ) r
     CROSS JOIN LATERAL (
         SELECT CASE WHEN r.marker IS NULL THEN 2 ELSE 1 END AS lookup
     ) d
WHERE v.id = d.lookup;

SELECT to_jsonb(v.*)
FROM view_people v,
     (notes n CROSS JOIN app.make_k() q)
     NATURAL LEFT JOIN LATERAL (
         SELECT (to_jsonb(v.*)->>'id')::int AS k, 1 AS marker
     ) r
     CROSS JOIN LATERAL (
         SELECT CASE WHEN r.marker IS NULL THEN 2 ELSE 1 END AS lookup
     ) d
WHERE v.id = d.lookup;
