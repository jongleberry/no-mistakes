import { beginTransaction, query, type QueryExecutor } from "@example/db";

async function load(id: string, options: { query?: QueryExecutor }) {
  return query("SELECT r.id FROM records r", [id], options);
}

export async function run(id: string) {
  await using tx = await beginTransaction();
  return load(id, { query: tx });
}
