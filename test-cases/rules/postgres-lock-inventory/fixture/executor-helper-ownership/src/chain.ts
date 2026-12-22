import { sql } from "@example/db";

function inspect(query, statement: string) {
  return query(statement);
}

function reserve(query) {
  return query(sql`SELECT id FROM jobs FOR UPDATE NOWAIT`);
}

export async function claim(query, statement: string) {
  await inspect(query, statement);
  await reserve(query);
}
