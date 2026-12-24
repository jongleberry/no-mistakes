import { query } from "@example/db";
import { conflictFor, filterFor, itemsFor, rowsFor, statementFor } from "@example/sql";
import sql from "sql-template-strings";

export async function jsonColumn(id: string) {
  await query(`UPDATE events AS event SET payload = desired.payload FROM (${filterFor(id)}) desired`);
}

export async function unreadTable(table: string, id: string) {
  await query(`UPDATE ${table} SET title = 'old' WHERE ${filterFor(id)}`);
}

export async function unreadItem(id: string) {
  await query(`WITH ${itemsFor(id)} SELECT id FROM articles`);
}

export async function tableWithJson(id: string) {
  await query(`INSERT INTO events (id) VALUES ${rowsFor(id)} ${conflictFor(id)}`);
}

export async function unreadAssignment(id: string) {
  await query(`UPDATE events SET account_id = 1, ${filterFor(id)} WHERE id = 1`);
}

export async function unreadColumns(id: string) {
  await query(`INSERT INTO events (id, ${filterFor(id)}) SELECT id FROM articles RETURNING id`);
}

export async function jsonConflict(id: string) {
  await query(
    `INSERT INTO events (id) VALUES (${filterFor(id)}) ON CONFLICT (id) DO UPDATE SET payload = excluded.payload`,
  );
}

export async function appendedToATableWithJson(id: string) {
  const statement = sql`UPDATE events SET account_id = ${id}`;
  statement.append(filterFor(id));
  await query(statement);
}

export async function onlyAParameter(statement: string, id: string) {
  await query(statement);
  await query(statementFor(id));
}

export async function domainOverJson(id: string) {
  await query(`UPDATE events SET remark = (${filterFor(id)}) WHERE id = 1`);
}

export async function storedChoice(id: string, title: boolean) {
  const statement = title
    ? `UPDATE articles SET title = ${filterFor(id)}`
    : `UPDATE events SET payload = ${filterFor(id)}`;
  await query(statement);
}

export async function secondStatement(id: string) {
  await query(`SET LOCAL statement_timeout = 0; ${statementFor(id)}`);
}
