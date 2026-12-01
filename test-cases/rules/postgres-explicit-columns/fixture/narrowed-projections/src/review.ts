import { query } from "@example/db";

export function projectionScopes() {
  query(`WITH r AS (SELECT * FROM users)
    SELECT r.id FROM r
    WHERE EXISTS (SELECT * FROM users)`);

  query(`WITH r AS (SELECT * FROM users)
    SELECT r.id FROM r ORDER BY r`);

  query(`WITH r AS (SELECT * FROM users)
    SELECT r.id FROM r ORDER BY r.id`);

  query(`SELECT r.id, s.payload FROM (SELECT * FROM users) r
    CROSS JOIN LATERAL (SELECT row_to_json(r) AS payload) s`);

  query(`SELECT s.id FROM (SELECT * FROM (SELECT * FROM users) t) s`);
  query(`SELECT s.* FROM (SELECT * FROM (SELECT * FROM users) t) s`);

  query(`SELECT c.id FROM
    (users u JOIN LATERAL (SELECT * FROM users WHERE id = u.id) c ON true)`);

  query(`SELECT c.* FROM
    (users u JOIN LATERAL (SELECT * FROM users WHERE id = u.id) c ON true)`);

  query(`WITH r AS (SELECT * FROM users)
    SELECT DISTINCT ON (r) r.id FROM r`);

  query(`WITH r AS (SELECT * FROM users)
    SELECT DISTINCT ON (r.id) r.id FROM r`);

  query(`WITH r AS (SELECT * FROM users)
    SELECT r.id FROM (r CROSS JOIN users u)`);

  query(`WITH r AS (SELECT * FROM users)
    SELECT r.* FROM (r CROSS JOIN users u)`);

  query(`WITH r AS (SELECT * FROM users)
    SELECT r.id, row_number() OVER w FROM r WINDOW w AS (ORDER BY r)`);

  query(`WITH r AS (SELECT * FROM users)
    SELECT r.id, row_number() OVER w FROM r WINDOW w AS (ORDER BY r.id)`);

  query(`WITH r AS (SELECT * FROM users)
    SELECT r.id, j.key FROM r CROSS JOIN LATERAL jsonb_each(to_jsonb(r)) j`);

  query(`SELECT x.id FROM (SELECT * FROM users) x, unnest(ARRAY[x]) u`);
}

export function wholeRowOperations() {
  query(`SELECT d.id FROM (SELECT DISTINCT * FROM users) d`);

  query(`SELECT d.id FROM (SELECT DISTINCT ON (id) * FROM users) d`);

  query(`SELECT (r).id FROM (SELECT * FROM users) r`);

  query(`SELECT d.id FROM (
    SELECT * FROM users EXCEPT SELECT * FROM users
  ) d`);

  query(`SELECT d.id FROM (
    SELECT * FROM users UNION SELECT * FROM users
  ) d`);

  query(`SELECT d.id FROM (
    SELECT * FROM users UNION ALL SELECT * FROM users
  ) d`);

  query(`SELECT d.id FROM (SELECT * FROM users) d NATURAL JOIN accounts a`);

  query(`WITH n AS (SELECT 1 AS one) (SELECT d.id FROM (SELECT * FROM users) d, n) ORDER BY d`);
}
