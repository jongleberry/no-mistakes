import { withTransaction } from "@example/transactions";
import { Pool } from "pg";

const pool = new Pool();

function schedule() {
  return Promise.resolve().then(() => pool.query("select 1"));
}

export async function unrelated(url, result) {
  return withTransaction(pool, async () => {
    const pending = fetch(url);
    return result;
  });
}

export async function matching(url) {
  return withTransaction(pool, async () => {
    const pending = fetch(url);
    return pending;
  });
}

export async function shadowed(ok, result) {
  return withTransaction(pool, async () => {
    const pending = schedule();
    if (ok) {
      const pending = result;
      return pending;
    }
    return result;
  });
}

export async function aliased(url) {
  return withTransaction(pool, async () => {
    const ignored = fetch(url);
    const pending = schedule();
    const alias = pending;
    return alias.finally(() => {});
  });
}
