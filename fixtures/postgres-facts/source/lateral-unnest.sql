SELECT ids.id FROM orchard_grove g
CROSS JOIN LATERAL unnest(ARRAY[(SELECT id FROM orchard_posts)]) AS ids(id);
SELECT u.pos FROM orchard_grove g
JOIN LATERAL pg_catalog.unnest(g.ids) WITH ORDINALITY AS u(id, pos) ON g.id = u.id;
SELECT u.label FROM orchard_grove g
JOIN LATERAL unnest(g.ids, ARRAY[(SELECT label FROM orchard_labels)])
WITH ORDINALITY AS u(id, label, pos) ON g.label = u.label;
SELECT * FROM pg_catalog.unnest($1::int[]) AS u(id);
SELECT * FROM LATERAL orchard.unnest($1::int[]) AS u(id);
SELECT * FROM orchard.unnest($1::int[]) AS u(id);
SELECT * FROM LATERAL orchard.unnest($1::int[], $2::text[]) AS u(id, label);
SELECT * FROM LATERAL "UNNEST"($1::int[]) AS u(id);
SELECT * FROM LATERAL generate_series(1, 3) AS u(id);
SELECT * FROM LATERAL pg_catalog.unnest($1::int[], $2::text[]) AS u(id, label);
SELECT * FROM pg_catalog.unnest($1::int[], $2::text[]) AS u(id, label);
