import { beginTransaction, runWithTransaction } from "./db";

export async function run(url: string) {
  {
    await using query = await beginTransaction();
    await query("SELECT 1");
  }
  await fetch(url);

  await runWithTransaction(undefined, async (query) => {
    await query("SELECT 1");
  });
  await fetch(url);
}
