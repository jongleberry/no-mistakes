import { query } from "@example/db";
import type { SQLStatement } from "sql-template-strings";
import { orderById } from "./given-helpers.mts";
import { console, JSON } from "./given-logger.mts";

function trace(statement: SQLStatement) {
  console.info(statement);
}

export async function importedConsole(id: string) {
  const s = orderById(id);
  console.info(s);
  await query(s); // GAP
}

export async function importedJson(id: string) {
  const s = orderById(id);
  JSON.stringify(s);
  await query(s); // GAP
}

export async function importedConsoleInHelper(id: string) {
  const s = orderById(id);
  trace(s);
  await query(s); // GAP
}
