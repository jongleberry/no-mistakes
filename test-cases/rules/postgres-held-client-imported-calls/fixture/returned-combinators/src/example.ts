import { withTransaction } from "@example/transactions";
import { Pool } from "pg";

const pool = new Pool();

function schedule() {
  return Promise.resolve().then(() => pool.query("select 1"));
}

export async function all() {
  return withTransaction(pool, async () => {
    const pending = schedule();
    return Promise.all([pending]);
  });
}

export async function allSettled() {
  return withTransaction(pool, async () => {
    const pending = schedule();
    return Promise.allSettled([pending]);
  });
}

export async function race() {
  return withTransaction(pool, async () => {
    const pending = schedule();
    return Promise.race([pending]);
  });
}

export async function any() {
  return withTransaction(pool, async () => {
    const pending = schedule();
    return Promise.any([pending]);
  });
}

export async function unrelated(result) {
  return withTransaction(pool, async () => {
    const pending = schedule();
    return Promise.all([result]);
  });
}

export async function shadowed(Promise) {
  return withTransaction(pool, async () => {
    const pending = schedule();
    return Promise.all([pending]);
  });
}

export async function resolved() {
  return withTransaction(pool, async () => {
    const pending = schedule();
    return Promise.resolve(pending);
  });
}

export async function forwarded(adopt) {
  return withTransaction(pool, async () => {
    const pending = schedule();
    return adopt(pending);
  });
}

export async function batch(ok, fallback) {
  return withTransaction(pool, async () => {
    const pending = schedule();
    const promises = [ok ? pending : fallback];
    return Promise.all(promises).then(values => values);
  });
}

export async function arrayOnly() {
  return withTransaction(pool, async () => {
    const pending = schedule();
    return [pending];
  });
}

export async function rejected() {
  return withTransaction(pool, async () => {
    const pending = schedule();
    return Promise.reject(pending);
  });
}
