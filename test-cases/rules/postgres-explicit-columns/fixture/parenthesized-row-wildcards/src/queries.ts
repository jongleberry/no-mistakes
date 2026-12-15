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

query(`SELECT (w::widgets).* FROM widgets AS w`);

query(`SELECT (NULL::unknown_row).*`);

query(`SELECT (make_row()).*`);

query(`SELECT (address).* FROM contacts AS address`);

query(`SELECT (address).* FROM contacts AS c`);

query(`SELECT (payload).* FROM envelopes AS payload`);

query(`SELECT (w).* FROM widgets AS w JOIN uncataloged AS u ON u.id = w.id`);

query(`SELECT (payload).* FROM envelopes, (SELECT 1 AS a) AS payload`);

query(`SELECT (w).* FROM widgets AS w(w, label)`);

query(`SELECT (address).* FROM contacts AS address(id, renamed_addr)`);

query(`SELECT (address).* FROM contact_envelopes AS address`);

query(`SELECT (address).* FROM mixed_contacts AS address`);

query(`SELECT ("Address").* FROM mixed_contacts AS "Address"`);

query(`SELECT *,
  (NULL::widgets).* FROM envelopes`);

query(`WITH c AS (SELECT payload AS c FROM envelopes) SELECT (c).* FROM c`);

query(`WITH c AS (SELECT (w::widgets).* FROM widgets AS w) SELECT id FROM c`);

query(`WITH c AS (SELECT (w::widgets).* FROM widgets AS w) SELECT * FROM c`);

query(`WITH c AS (SELECT DISTINCT (w::widgets).* FROM widgets AS w) SELECT id FROM c`);

query(`SELECT id FROM (SELECT (w::widgets).* FROM widgets AS w) AS sub`);

query(`SELECT id FROM (SELECT (d::widgets).* FROM (SELECT * FROM widgets) AS d) AS s`);

query(`WITH d AS (SELECT * FROM widgets), s AS (SELECT (d::widgets).* FROM d) SELECT id FROM s`);
