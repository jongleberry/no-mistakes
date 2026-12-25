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
