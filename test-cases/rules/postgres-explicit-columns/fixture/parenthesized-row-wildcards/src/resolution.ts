import { query } from "@example/db";
import sql, { SQLStatement } from "sql-template-strings";

query(`SELECT p.id FROM envelopes CROSS JOIN LATERAL (SELECT (payload).* FROM contacts AS payload) AS p`);
export function correlated(extra: SQLStatement) {
  const q = sql`SELECT p.id FROM envelopes CROSS JOIN LATERAL (SELECT (payload).* FROM contacts AS payload) AS p WHERE `;
  if (extra) q.append(extra);
  return query(q);
}

query(`SELECT id FROM (SELECT (payload::widgets).* FROM (SELECT * FROM envelopes) AS payload) AS s`);
query(`WITH payload AS (SELECT * FROM envelopes) SELECT id FROM (SELECT (payload::widgets).* FROM payload) AS s`);
query(`SELECT id FROM (SELECT (w::widgets).* FROM (SELECT * FROM widgets) AS w) AS s`);
query(`WITH w AS (SELECT * FROM widgets) SELECT id FROM (SELECT (w::widgets).* FROM w) AS s`);

query(`SELECT DISTINCT (u).* FROM (SELECT id FROM widgets UNION SELECT id FROM widgets) AS u`);
query(`(SELECT e.id FROM envelopes AS e) ORDER BY (NULL::uuid, NULL::text) IN (SELECT (payload).* FROM contacts AS payload)`);
query(`SELECT l.* FROM widgets AS j CROSS JOIN LATERAL (SELECT (j).* FROM (contacts AS c CROSS JOIN envelopes AS e) AS j) AS l`);
query(`WITH envelopes AS (SELECT 1) UPDATE envelopes AS e SET id = e.id RETURNING (NULL::uuid, NULL::text) IN (SELECT (payload).* FROM contacts AS payload)`);
query(`WITH envelopes AS (SELECT 1) DELETE FROM envelopes AS e RETURNING (NULL::uuid, NULL::text) IN (SELECT (payload).* FROM contacts AS payload)`);
query(`WITH envelopes AS (SELECT 1) MERGE INTO envelopes AS e USING widgets AS w ON e.id = w.id WHEN MATCHED AND (NULL::uuid, NULL::text) IN (SELECT (payload).* FROM contacts AS payload) THEN DELETE`);

query(`SELECT id FROM (SELECT (payload::widgets).* FROM (SELECT * FROM envelopes) AS payload(id, body)) AS s`);
query(`WITH payload AS (SELECT * FROM envelopes) SELECT (payload::widgets).id, row_to_json(payload.*) FROM payload`);
query(`WITH payload AS (SELECT * FROM envelopes) SELECT (payload::widgets).id FROM payload UNION ALL SELECT id FROM payload`);
query(`SELECT DISTINCT (u).* FROM (SELECT id FROM widgets UNION ALL SELECT id FROM widgets) AS u`);
query(`SELECT payload FROM (WITH c(id, body) AS (SELECT * FROM envelopes) SELECT * FROM c) AS payload`);
query(`SELECT DISTINCT (payload).* FROM (SELECT id, payload FROM envelopes UNION SELECT id, payload FROM envelopes) AS payload`);
query(`WITH u(id, payload) AS (SELECT id, payload AS body FROM envelopes UNION SELECT id, payload FROM envelopes) SELECT DISTINCT (payload).* FROM u AS payload`);
query(`WITH u(id, body) AS (SELECT id, payload FROM envelopes UNION SELECT id, payload FROM envelopes) SELECT DISTINCT (payload).* FROM u AS payload`);

export function independent(extra: SQLStatement) {
  const q = sql`SELECT p.id FROM envelopes CROSS JOIN (SELECT (payload).* FROM contacts AS payload) AS p WHERE `;
  if (extra) q.append(extra);
  return query(q);
}

export function beyondParent(extra: SQLStatement) {
  const q = sql`SELECT (SELECT p.id FROM widgets CROSS JOIN (SELECT (payload).* FROM contacts AS payload) AS p LIMIT 1) FROM envelopes WHERE `;
  if (extra) q.append(extra);
  return query(q);
}

export function laterInput(extra: SQLStatement) {
  const q = sql`SELECT p.id FROM widgets CROSS JOIN LATERAL (SELECT (payload).* FROM contacts AS payload) AS p CROSS JOIN envelopes WHERE `;
  if (extra) q.append(extra);
  return query(q);
}

query(`WITH u AS (SELECT id FROM widgets UNION SELECT id FROM widgets) SELECT DISTINCT id FROM u`);
query(`WITH u(widget_id) AS (SELECT id FROM widgets UNION SELECT id FROM widgets) SELECT DISTINCT widget_id FROM u`);
query(`WITH u(widget_id) AS (SELECT id FROM widgets UNION SELECT id FROM widgets) SELECT DISTINCT widget_id, unnest(ARRAY[1,1]) FROM u`);
query(`WITH u AS (SELECT id FROM widgets UNION SELECT id FROM widgets) SELECT DISTINCT u.*, generate_series(1,2) % 1 AS n FROM u`);
query(`WITH u AS (SELECT id FROM widgets UNION SELECT id FROM widgets) SELECT DISTINCT id FROM u GROUP BY GROUPING SETS ((id), (id))`);

export function joinedInput(extra: SQLStatement) {
  const q = sql`SELECT p.id FROM (envelopes CROSS JOIN (SELECT (payload).* FROM contacts AS payload) AS p) WHERE `;
  if (extra) q.append(extra);
  return query(q);
}

query(`WITH u AS (SELECT id FROM widgets UNION SELECT id FROM widgets) SELECT DISTINCT id FROM u GROUP BY id`);

export function wrappedLateral(extra: SQLStatement) {
  const q = sql`SELECT p.id FROM envelopes CROSS JOIN LATERAL ((SELECT (payload).* FROM contacts AS payload)) AS p WHERE `;
  if (extra) q.append(extra);
  return query(q);
}

export function wrappedIndependent(extra: SQLStatement) {
  const q = sql`SELECT p.id FROM envelopes CROSS JOIN ((SELECT (payload).* FROM contacts AS payload)) AS p WHERE `;
  if (extra) q.append(extra);
  return query(q);
}

export function wrappedJoinedInput(extra: SQLStatement) {
  const q = sql`SELECT p.id FROM (envelopes CROSS JOIN ((SELECT (payload).* FROM contacts AS payload)) AS p) WHERE `;
  if (extra) q.append(extra);
  return query(q);
}

export function wrappedJoinedLateral(extra: SQLStatement) {
  const q = sql`SELECT p.id FROM (envelopes CROSS JOIN LATERAL ((SELECT (payload).* FROM contacts AS payload)) AS p) WHERE `;
  if (extra) q.append(extra);
  return query(q);
}

export function wrappedJoinedOuter(extra: SQLStatement) {
  const q = sql`SELECT (SELECT p.id FROM (widgets CROSS JOIN ((SELECT (payload).* FROM contacts AS payload)) AS p) LIMIT 1) FROM envelopes WHERE `;
  if (extra) q.append(extra);
  return query(q);
}
