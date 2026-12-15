import { query } from "@example/db";

query(`WITH seed AS (SELECT * FROM widgets),
  forwarded AS (
    SELECT seed.* FROM seed UNION ALL SELECT (w).* FROM widgets AS w
  )
  SELECT id FROM forwarded`);

query(`WITH seed AS (SELECT * FROM widgets),
  forwarded AS (
    SELECT seed.* FROM seed UNION ALL SELECT (ROW(NULL::uuid, 'label'::text)).*
  )
  SELECT id FROM forwarded`);

query(`SELECT (w).* FROM widgets AS w`);

query(`WITH seed AS (SELECT * FROM widgets),
  forwarded AS (
    SELECT (seed).* FROM seed UNION ALL SELECT (w).* FROM widgets AS w
  )
  SELECT id FROM forwarded`);

query(`WITH seed AS (SELECT * FROM widgets)
  SELECT (seed).* FROM seed`);

query(`WITH seed AS (SELECT * FROM widgets),
  forwarded AS (
    SELECT seed.* FROM seed UNION ALL SELECT (NULL::uuid, 'label'::text).*
  )
  SELECT id FROM forwarded`);

query(`SELECT (ROW(NULL::uuid, 'label'::text)).*`);

query(`UPDATE widgets AS w SET label = 'ok' RETURNING (w).*`);
