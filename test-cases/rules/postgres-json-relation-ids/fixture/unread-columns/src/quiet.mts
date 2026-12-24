import { query } from "@example/db";
import { conflictFor, filterFor, pendingSql, rowsFor } from "@example/sql";
import sql from "sql-template-strings";

// `advised.mts` has the twins of these cases.
const COLUMNS = ["id", "title"].map((name) => `a.${name}`).join(", ");

export async function knownColumn() {
  await query(`/* refreshFlags */
    UPDATE articles AS article SET has_links = desired.has_links
    FROM (SELECT id, EXISTS (${pendingSql("candidate.id")}) AS has_links FROM articles candidate) desired
    WHERE article.id = desired.id`);
}

export async function removed(table: string, id: string) {
  await query(`DELETE FROM ${table} USING articles a WHERE a.id = $1 AND ${filterFor(id)}`, [id]);
}

export async function knownColumnsInAnItem(account: string, invited: string) {
  await query(
    `WITH added AS (
      INSERT INTO invitations (account_id, invited_id, kind) VALUES ($1, $2, 'friend') RETURNING *
    ) SELECT ` + COLUMNS + ` FROM articles a JOIN added ON added.id = a.id`,
    [account, invited],
  );
}

export async function tableWithoutJson(account: string) {
  await query(`INSERT INTO invitations (account_id, kind) VALUES ${rowsFor(account)} ${conflictFor(account)}`);
}

export async function knownColumnBesideJson(id: string) {
  await query(`UPDATE events SET account_id = ${filterFor(id)} WHERE ${filterFor(id)}`);
}

export async function closedInsert(id: string) {
  await query(`INSERT INTO events (id) SELECT id FROM articles WHERE ${filterFor(id)} RETURNING id`);
}

export async function knownConflict(id: string) {
  await query(
    `INSERT INTO events (id) VALUES (${filterFor(id)}) ON CONFLICT (id) DO UPDATE SET account_id = 1 WHERE ${filterFor(id)}`,
  );
}

export async function appendedToKnownColumns(id: string) {
  const statement = sql`UPDATE articles SET title = ${id}`;
  statement.append(filterFor(id));
  await query(statement);
}

export async function storedChoice(id: string, title: boolean) {
  const statement = title
    ? `UPDATE articles SET title = ${filterFor(id)}`
    : `UPDATE events SET account_id = 1 WHERE ${filterFor(id)}`;
  await query(statement);
}

export async function textAfterAnUnreadPart(id: string) {
  await query("DELETE FROM articles WHERE id IN (" + filterFor(id) + `${id}` + ")");
}
