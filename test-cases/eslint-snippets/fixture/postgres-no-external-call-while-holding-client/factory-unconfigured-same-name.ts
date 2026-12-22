import { beginTransaction } from "./other-db";
import { beginTransaction as configuredBegin } from "./db";

async function queryOnly(query: (sql: string) => Promise<unknown>) {
  await query("SELECT 1");
}

async function localFactory() {
  return { commit: async () => {}, [Symbol.asyncDispose]: async () => {} };
}

export async function unconfiguredAndCleanHelper(url: string) {
  await using other = await beginTransaction();
  await fetch(url);
  await other.commit();

  await using local = await localFactory();
  await fetch(url);
  await local.commit();

  await using real = await configuredBegin();
  await queryOnly(real);
  await real.commit();
  await fetch(url);
}
