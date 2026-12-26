import { query } from "@example/db";
import { statement } from "@example/sql";
import { addEvent } from "./helpers.mts";

// One branch of each choice cannot be read; the literal branch is harmless.
export async function unreadBranches(id: string, userId: string, flag: boolean, input?: string) {
  await query(flag ? "SELECT 1" : addEvent(id, userId));
  await query(input ?? "SELECT 1");
  await query(input || "SELECT 1");
}

// Every branch is read completely: quiet.
export async function readBranches(flag: boolean) {
  const fallback = "SELECT 2";
  await query(flag ? "SELECT 1" : "SELECT 2");
  await query(fallback ?? "SELECT 1");
  await query(fallback || "SELECT 1");
}

// An unread statement after a known one.
export async function unreadStatements(id: string) {
  await query(`SET LOCAL statement_timeout = 0; ${statement(id)}`);
}

// The second spelling of ANALYZE does not hide the unread statement it explains.
export async function analyseSpelling(id: string) {
  await query("EXPLAIN ANALYSE " + statement(id));
}

// The second statement is read completely: quiet.
export async function readStatements() {
  await query(`SET LOCAL statement_timeout = 0; SELECT 1`);
  await query("SET LOCAL statement_timeout = 0; INSERT INTO events (id) VALUES (1)");
}

// A known statement that ends in `;` ends there: no unread statement follows.
export async function terminatedUnreads(column: string, table: string) {
  await query(`SELECT id FROM events ORDER BY ${column};`);
  await query(`DELETE FROM ${table};`);
  await query(`SELECT id FROM ${table}
    WHERE id = $1;`);
  let text = "SELECT id FROM events;";
  await query(text);
}

// A hoisted rewrite can replace the text before the call although its body is later.
export async function rewrittenUnreads(id: string) {
  let text = "SELECT id FROM events;";
  rewrite();
  await query(text);
  function rewrite() {
    text = statement(id);
  }
}
