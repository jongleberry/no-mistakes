import { query } from "@example/db";

query(`WITH seed AS (SELECT * FROM widgets),
  forwarded AS (SELECT * FROM seed)
  SELECT forwarded.id FROM forwarded`);

query(`WITH seed AS (SELECT * FROM widgets),
  forwarded AS (SELECT * FROM seed)
  SELECT forwarded.* FROM forwarded`);

query(`WITH seed AS (SELECT * FROM widgets),
  forwarded AS (SELECT * FROM seed)
  SELECT forwarded.id, row_to_json(seed) FROM forwarded CROSS JOIN seed`);

query(`WITH widgets AS (SELECT * FROM widgets)
  SELECT id FROM widgets`);

query(`WITH widgets AS (SELECT * FROM widgets)
  SELECT widgets.* FROM widgets`);

query(`WITH seed AS (SELECT * FROM widgets)
  SELECT seed.id, (
    WITH seed AS (SELECT 1 AS id) SELECT row_to_json(seed) FROM seed
  ) FROM seed`);
