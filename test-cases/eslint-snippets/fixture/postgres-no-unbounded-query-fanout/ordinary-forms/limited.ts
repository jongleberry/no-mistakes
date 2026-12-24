import { inAliasPath } from "@/transactions";
import * as db from "@example/db";
import { query, withConnection } from "@example/db";
import { inPackage, inTransaction as renamed } from "@example/transactions";
import type { Database } from "@example/transactions";
import pLimit from "p-limit";
import { queue, scheduler, withRetry } from "./limits";
import { inTransaction } from "./transactions";

const SQL = "SELECT * FROM users WHERE id = $1";
const limit = pLimit(5);

// The limiter decides when the inner function runs.
export async function limited(ids: string[]) {
  return Promise.all(ids.map((id) => limit(() => query(SQL, [id]))));
}

export async function limitedAsync(ids: string[]) {
  return Promise.all(
    ids.map(async (id) => {
      const rows = await limit(async () => {
        return await query(SQL, [id]);
      });
      return rows[0];
    }),
  );
}

export async function limitedMethods(ids: string[]) {
  await Promise.all(ids.map((id) => queue.add(() => query(SQL, [id]))));
  await Promise.all(ids.map((id) => scheduler.schedule({ weight: 1 }, () => query(SQL, [id]))));
}

export async function limitedByName(ids: string[]) {
  return Promise.all(
    ids.map((id) => {
      const load = () => query(SQL, [id]);
      return limit(load);
    }),
  );
}

export async function limitedDeclaration(ids: string[]) {
  return Promise.all(
    ids.map((id) => {
      function load() {
        return query(SQL, [id]);
      }
      return limit(load);
    }),
  );
}

export async function limitedReference(ids: string[]) {
  const load = (id: string) => limit(() => query(SQL, [id]));
  return Promise.all(ids.map(load));
}

// One file does not show whether an unknown call limits.
export async function retried(ids: string[]) {
  return Promise.all(ids.map((id) => withRetry(() => query(SQL, [id]))));
}

// A query outside the limiter still runs for each item at once.
export async function outsideTheLimiter(ids: string[]) {
  return Promise.all( // report
    ids.map(async (id) => {
      await query(SQL, [id]);
      return limit(() => query(SQL, [id]));
    }),
  );
}

export async function startedBeforeTheLimiter(ids: string[]) {
  return Promise.all(ids.map((id) => limit(query(SQL, [id])))); // report
}

export async function calledByName(ids: string[]) {
  return Promise.all( // report
    ids.map((id) => {
      const load = () => query(SQL, [id]);
      return load();
    }),
  );
}

// These calls run the function without a limit.
export async function chained(ids: string[], ready: Promise<void>) {
  await Promise.all(ids.map((id) => ready.then(() => query(SQL, [id])))); // report
  await Promise.all(ids.map((id) => ready.catch(() => query(SQL, [id])))); // report
  const tasks = ids.map((id) => ready.then(() => query(SQL, [id])));
  await Promise.all(tasks); // report
}

export async function nested(groups: string[][]) {
  return Promise.all(groups.map((ids) => ids.map((id) => query(SQL, [id])))); // report
}

export async function mappedByLimiter(groups: string[][]) {
  return Promise.all(groups.map((ids) => limit.map(ids, (id) => query(SQL, [id]))));
}

export async function connected(ids: string[]) {
  await Promise.all(ids.map((id) => withConnection(() => query(SQL, [id])))); // report
  await Promise.all(ids.map((id) => db.pool.run(() => query(SQL, [id])))); // report
  await Promise.all(ids.map((id) => inTransaction(() => query(SQL, [id])))); // report
}

export async function converted(groups: string[][]) {
  return Promise.all( // report
    groups.map((ids) => Promise.all(Array.from(ids, (id) => query(SQL, [id])))),
  );
}

// A wrapper listed in `transactionCallbackNames` runs the function, wherever it comes from.
async function inSameFile<T>(run: () => Promise<T>) {
  return await run();
}

export async function listed(ids: string[], database: Database) {
  const { inTransaction: destructured } = database;
  const load = (id: string) => inPackage(() => query(SQL, [id]));
  await Promise.all(ids.map((id) => inPackage(() => query(SQL, [id])))); // report
  await Promise.all(ids.map((id) => inAliasPath(() => query(SQL, [id])))); // report
  await Promise.all(ids.map((id) => renamed(() => query(SQL, [id])))); // report
  await Promise.all(ids.map((id) => inSameFile(() => query(SQL, [id])))); // report
  await Promise.all(ids.map((id) => database.inTransaction(() => query(SQL, [id])))); // report
  await Promise.all(ids.map((id) => destructured(() => query(SQL, [id])))); // report
  await Promise.all(ids.map(load)); // report
}

export async function listedWithMoreArguments(ids: string[], database: Database) {
  const options = { isolation: "serializable" };
  await Promise.all(ids.map((id) => inTransaction(() => query(SQL, [id]), options))); // report
  await Promise.all(ids.map((id) => database.inTransaction(options, () => query(SQL, [id])))); // report
  await Promise.all(ids.map((id) => inPackage("read", () => query(SQL, [id]), options))); // report
}

export class Repository {
  constructor(private readonly database: Database) {}

  async loadAll(ids: string[]) {
    return Promise.all(ids.map((id) => this.database.inTransaction(() => query(SQL, [id])))); // report
  }
}

// A limiter around a listed wrapper still limits it.
export async function limitedTransaction(ids: string[]) {
  return Promise.all(ids.map((id) => limit(() => inTransaction(() => query(SQL, [id])))));
}
