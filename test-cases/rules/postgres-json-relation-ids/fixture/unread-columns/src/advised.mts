import { query } from "@example/db";
import { conflictFor, filterFor, itemsFor, rowsFor, statementFor } from "@example/sql";
import sql from "sql-template-strings";

function eventsUpdate(id: string) {
  return pick(id).text;
}

function readOrUnread(id: string, title: boolean) {
  if (title) return `UPDATE articles SET title = ${filterFor(id)}`;
  return pick(id).text;
}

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

// No migration in the catalog adds `meta`.
export async function columnThatTheCatalogDoesNotHave(id: string) {
  await query(`INSERT INTO articles (id, meta) VALUES (1, ${filterFor(id)})`);
  await query(`UPDATE articles SET meta = ${filterFor(id)} WHERE id = 1`);
  await query(`INSERT INTO articles (id) VALUES ${rowsFor(id)} ON CONFLICT (id) DO UPDATE SET meta = excluded.meta`);
  await query(`MERGE INTO articles USING drafts ON ${filterFor(id)} WHEN MATCHED THEN UPDATE SET meta = drafts.meta`);
}

export async function joinedStatements(id: string, separator: string) {
  await query(["SET LOCAL statement_timeout = 0", statementFor(id)].join("; "));
  await query(["SET LOCAL statement_timeout = 0", ";", statementFor(id)].join("\n"));
  await query(["SET LOCAL statement_timeout = 0", statementFor(id)].join(separator));
}

export async function choiceWithAnUnreadArm(id: string, title: boolean) {
  const statement = title ? `UPDATE articles SET title = ${filterFor(id)}` : eventsUpdate(id);
  await query(statement);
  await query(title ? `UPDATE articles SET title = ${filterFor(id)}` : eventsUpdate(id));
  await query(readOrUnread(id, title));
}

export async function appendedStatement(id: string) {
  let statement = `UPDATE articles SET title = ${filterFor(id)}`;
  statement += "; UPDATE events SET payload = '{}'";
  await query(statement);
}
