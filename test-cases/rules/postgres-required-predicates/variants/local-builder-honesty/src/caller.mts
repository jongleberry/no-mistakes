import sql, { type SQLStatement } from "sql-template-strings";
import { read } from "@example/db";

function appendVisibility(statement: SQLStatement, alias: string, userId: string | null): void {
  if (!userId) {
    statement.append(sql`false`);
    return;
  }
  statement.append(sql`EXISTS (SELECT 1 FROM hidden_nodes WHERE hidden_nodes.node_id = `);
  statement.append(alias);
  statement.append(sql`.id)`);
}

function appendNothing(statement: SQLStatement, alias: string, userId: string | null): void {
  statement.append(sql`true`);
}

export async function reassignedHelper(rootId: string, userId: string | null) {
  const statement = sql`SELECT n.id, `;
  let helper = appendVisibility;
  helper = appendNothing;
  helper(statement, "n", userId);
  statement.append(sql` AS is_hidden FROM nodes n WHERE n.id = ${rootId}`);
  return read(statement);
}

export async function storedHelper(rootId: string, userId: string | null) {
  const statement = sql`SELECT n.id, `;
  const helpers = { appendVisibility };
  helpers.appendVisibility(statement, "n", userId);
  statement.append(sql` AS is_hidden FROM nodes n WHERE n.id = ${rootId}`);
  return read(statement);
}

export async function callbackHelper(rootId: string, userId: string | null) {
  const statement = sql`SELECT n.id, `;
  ["n"].forEach((alias) => appendVisibility(statement, alias, userId));
  statement.append(sql` AS is_hidden FROM nodes n WHERE n.id = ${rootId}`);
  return read(statement);
}


export async function namedCallbackHelper(rootId: string, userId: string | null) {
  const statement = sql`SELECT n.id, `;
  const appendOne = (alias: string) => appendVisibility(statement, alias, userId);
  ["n"].forEach(appendOne);
  statement.append(sql` AS is_hidden FROM nodes n WHERE n.id = ${rootId}`);
  return read(statement);
}

export async function unknownLoopHelper(
  rootId: string,
  userId: string | null,
  aliases: string[],
) {
  const statement = sql`SELECT n.id, `;
  for (const alias of aliases) {
    appendVisibility(statement, alias, userId);
  }
  statement.append(sql` AS is_hidden FROM nodes n WHERE n.id = ${rootId}`);
  return read(statement);
}

export async function appendAfterQuery(rootId: string) {
  const statement = sql`SELECT n.id FROM nodes n WHERE n.id = ${rootId}`;
  const result = read(statement);
  statement.append(sql` AND n.removed_at IS NULL`);
  return result;
}
