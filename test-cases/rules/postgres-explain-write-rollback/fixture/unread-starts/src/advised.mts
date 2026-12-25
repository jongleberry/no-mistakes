import { query } from "@example/db";
import { filterFor, statementFor } from "@example/sql";

export async function unreadStarts(id: string, statement: string) {
  await query(`${statementFor(id)} WHERE id = 1`);
  await query(statement);
}

export async function storedChoice(id: string, remove: boolean) {
  const statement = remove ? `DELETE FROM jobs WHERE ${id}` : `${id} FROM jobs`;
  await query(statement);
  const plan = remove ? `SELECT ${id}` : `EXPLAIN ANALYZE DELETE FROM jobs WHERE ${id}`;
  await query(plan);
  const imported = remove ? `SELECT ${filterFor(id)}` : `EXPLAIN ANALYZE DELETE FROM jobs WHERE ${filterFor(id)}`;
  await query(imported);
}

export async function trimmed(id: string) {
  await query(`${statementFor(id)}
  `.trim());
}

export async function joined(id: string, head: string) {
  const text = [head, "FROM jobs", filterFor(id)].filter(Boolean).join(" ");
  await query(text);
  await query(["", statementFor(id)].join("\n"));
  await query(["EXPLAIN ANALYZE", statementFor(id)].join("\n"));
}

export async function shadowed(id: string, remove: boolean) {
  const statement = remove ? `DELETE FROM jobs WHERE ${id}` : `SELECT ${id}`;
  await Promise.all([id].map((statement) => query(statement)));
  return statement;
}

export async function joinedStatements(id: string) {
  await query(["SET LOCAL statement_timeout = 0", statementFor(id)].join("; "));
  await query(`SET LOCAL statement_timeout = 0; ${statementFor(id)}`.trim());
}

function jobsPlan(id: string) {
  return pick(id).text;
}

export async function choiceWithAnUnreadArm(id: string, remove: boolean) {
  await query(remove ? `DELETE FROM jobs WHERE ${filterFor(id)}` : jobsPlan(id));
}
