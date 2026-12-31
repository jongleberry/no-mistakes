import { query } from "db";
import { tables } from "./tables.mts";
declare function consume(value?: string[]): boolean;

export function push() {
  const arms = tables.map(
    (t) =>
      `SELECT '${t}'::text AS parent_table, batch_id FROM (SELECT batch_id FROM ONLY ${t}__default ORDER BY batch_id LIMIT $1) AS sample`,
  );
  arms.push("extra");
  return query(`WITH samples AS (${arms.join(" UNION ALL ")}) SELECT * FROM samples`);
}

export function sort() {
  const arms = tables.map(
    (t) =>
      `SELECT '${t}'::text AS parent_table, batch_id FROM (SELECT batch_id FROM ONLY ${t}__default ORDER BY batch_id LIMIT $1) AS sample`,
  );
  arms.sort();
  return query(`WITH samples AS (${arms.join(" UNION ALL ")}) SELECT * FROM samples`);
}

export function reverse() {
  const arms = tables.map(
    (t) =>
      `SELECT '${t}'::text AS parent_table, batch_id FROM (SELECT batch_id FROM ONLY ${t}__default ORDER BY batch_id LIMIT $1) AS sample`,
  );
  arms.reverse();
  return query(`WITH samples AS (${arms.join(" UNION ALL ")}) SELECT * FROM samples`);
}

export function splice() {
  const arms = tables.map(
    (t) =>
      `SELECT '${t}'::text AS parent_table, batch_id FROM (SELECT batch_id FROM ONLY ${t}__default ORDER BY batch_id LIMIT $1) AS sample`,
  );
  arms.splice(0, 1);
  return query(`WITH samples AS (${arms.join(" UNION ALL ")}) SELECT * FROM samples`);
}

export function indexWrite() {
  const arms = tables.map(
    (t) =>
      `SELECT '${t}'::text AS parent_table, batch_id FROM (SELECT batch_id FROM ONLY ${t}__default ORDER BY batch_id LIMIT $1) AS sample`,
  );
  arms[0] = "extra";
  return query(`WITH samples AS (${arms.join(" UNION ALL ")}) SELECT * FROM samples`);
}

export function reassign() {
  let arms = tables.map(
    (t) =>
      `SELECT '${t}'::text AS parent_table, batch_id FROM (SELECT batch_id FROM ONLY ${t}__default ORDER BY batch_id LIMIT $1) AS sample`,
  );
  arms = [];
  return query(`WITH samples AS (${arms.join(" UNION ALL ")}) SELECT * FROM samples`);
}

export function alias() {
  const arms = tables.map(
    (t) =>
      `SELECT '${t}'::text AS parent_table, batch_id FROM (SELECT batch_id FROM ONLY ${t}__default ORDER BY batch_id LIMIT $1) AS sample`,
  );
  const copy = arms;
  copy.reverse();
  return query(`WITH samples AS (${arms.join(" UNION ALL ")}) SELECT * FROM samples`);
}

export function loop() {
  const arms = tables.map(
    (t) =>
      `SELECT '${t}'::text AS parent_table, batch_id FROM (SELECT batch_id FROM ONLY ${t}__default ORDER BY batch_id LIMIT $1) AS sample`,
  );
  while (consume()) {
    query(`WITH samples AS (${arms.join(" UNION ALL ")}) SELECT * FROM samples`);
    arms.reverse();
  }
}

export function callback() {
  const arms = tables.map(
    (t) =>
      `SELECT '${t}'::text AS parent_table, batch_id FROM (SELECT batch_id FROM ONLY ${t}__default ORDER BY batch_id LIMIT $1) AS sample`,
  );
  change();
  query(`WITH samples AS (${arms.join(" UNION ALL ")}) SELECT * FROM samples`);
  function change() {
    arms.reverse();
  }
}
