import { query } from "@example/db";

query(`WITH seed AS (SELECT * FROM widgets),
  forwarded AS ((SELECT s.* FROM seed AS s) UNION ALL SELECT * FROM seed)
  SELECT id FROM forwarded`);

query(`WITH seed AS (SELECT * FROM widgets),
  forwarded AS (SELECT DISTINCT * FROM seed)
  SELECT id FROM forwarded`);

query(`WITH seed AS (SELECT * FROM widgets),
  forwarded AS (SELECT * FROM seed ORDER BY seed)
  SELECT id FROM forwarded`);

query(`WITH seed AS (SELECT * FROM widgets),
  forwarded AS (SELECT * FROM (seed NATURAL JOIN (SELECT id FROM widgets) AS labels))
  SELECT id FROM forwarded`);

query(`WITH seed AS (SELECT * FROM widgets)
  SELECT id, label FROM seed UNION ALL TABLE seed`);

query(`WITH seed AS (SELECT * FROM widgets)
  SELECT seed.id, (
    WITH RECURSIVE seed AS (SELECT 1 AS id) SELECT row_to_json(seed) FROM seed
  ) FROM seed`);

query(`WITH seed AS (SELECT * FROM widgets)
  SELECT (
    WITH seed AS (SELECT * FROM seed) SELECT seed.id FROM seed
  )`);

query(`WITH seed AS (SELECT * FROM widgets)
  SELECT (
    WITH seed AS (SELECT * FROM seed) SELECT row_to_json(seed) FROM seed
  )`);

query(`SELECT forwarded.id
  FROM (WITH seed AS (SELECT * FROM widgets) SELECT * FROM seed) AS forwarded`);
