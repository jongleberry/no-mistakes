import { query, sql } from "@example/db";
import SQL from "sql-template-strings";

export function copyAccount(id: string, scopes: string[], tail: string) {
  query(sql`WITH candidate AS (SELECT uuidv7() AS id)
    INSERT INTO accounts (id, owner_id, scopes)
    SELECT candidate.id, ${id}::uuid, ${scopes}::api_scopes[] FROM candidate
    WHERE EXISTS (SELECT 1 FROM users WHERE id = ${id}::uuid)
    RETURNING id`);
  query(SQL`SELECT id FROM `.append(tail));
  query(`INSERT INTO accounts (id) VALUES ${tail}`);
  query(`WITH candidate AS (SELECT 1) ${tail}`);
  query(`LOCK TABLE accounts IN ACCESS EXCLUSIVE MODE${tail}`);
  query("SELECT FROM");
  query(SQL`SELECT FROM; SELECT id FROM `.append(tail));
  query(`SELECT id FROM
    ${tail}; SELECT FROM`);
  query(SQL`SELECT ';' AS marker FROM `.append(tail));
  query(SQL`SELECT FROM; SELECT '`.append(tail));
  query(SQL`SELECT 1_; SELECT id FROM `.append(tail));
  query(SQL`SELECT (._); SELECT id FROM `.append(tail));
  query(SQL`SELECT 1 GROUP BY DISTINCT/* group */ROLLUP (()); SELECT FROM; SELECT id FROM `.append(tail));
  query(SQL`SELECT E'bad\\uZZZZ'; SELECT id FROM `.append(tail));
  query(SQL`SELECT E'it\\'s; still a value\\uZZZZ' FROM `.append(tail));
}

export function findAccount(tail: string) {
  const scopes = sql.raw(tail);
  query(sql`SELECT id FROM accounts WHERE scopes && ${scopes}::api_scopes[]`);
}

export const accountProjection = function accountProjection(stop: boolean) {
  if (!stop) query(sql`SELECT ${accountProjection(true)}`);
  return sql`now()`;
};
