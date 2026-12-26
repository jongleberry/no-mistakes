SELECT * FROM unnest($1::uuid[]) AS ids(id);
SELECT * FROM unnest(ARRAY[(SELECT id FROM orchard_posts)]) ids(id)
JOIN orchard_eligible e ON e.post_id = ids.id;
WITH picks AS (
  SELECT u.id, u.label, u.pos FROM unnest($1::uuid[], $2::text[])
  WITH ORDINALITY AS u(id, label, pos)
) SELECT * FROM picks;
SELECT * FROM unnest(ARRAY[(ARRAY[1, 2])[1]]) AS flags(flag);
