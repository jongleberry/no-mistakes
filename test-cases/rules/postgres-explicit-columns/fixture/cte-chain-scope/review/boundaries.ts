import { query } from "@example/db";

query(`WITH seed AS (SELECT * FROM widgets),
  forwarded AS (SELECT seed.* FROM seed UNION ALL SELECT id, label FROM widgets)
  SELECT id FROM forwarded`);

query(`WITH seed AS (SELECT * FROM widgets),
  forwarded AS ((SELECT seed.* FROM seed
    UNION ALL (SELECT seed.* FROM seed UNION ALL SELECT id, label FROM widgets)))
  SELECT id FROM forwarded`);

query(`WITH seed AS (SELECT * FROM widgets),
  forwarded AS (SELECT seed.* FROM seed UNION ALL VALUES (NULL::uuid, 'label'))
  SELECT id FROM forwarded`);

query(`WITH seed AS (SELECT * FROM widgets)
  SELECT seed.id FROM seed CROSS JOIN
    ((SELECT id FROM widgets) AS labels NATURAL JOIN (SELECT id FROM widgets) AS categories)`);

query(`WITH seed AS (SELECT * FROM widgets)
  SELECT seed.id FROM (seed NATURAL JOIN (SELECT id FROM widgets) AS labels)`);

query(`WITH seed AS (SELECT * FROM widgets)
  SELECT seed.id FROM (seed CROSS JOIN (SELECT id AS category_id FROM widgets) AS categories
    NATURAL JOIN (SELECT id FROM widgets) AS labels)`);

query(`WITH seed AS (SELECT * FROM widgets)
  SELECT seed.id FROM (SELECT id FROM widgets) AS labels
    NATURAL JOIN (SELECT id FROM widgets) AS categories CROSS JOIN seed`);
