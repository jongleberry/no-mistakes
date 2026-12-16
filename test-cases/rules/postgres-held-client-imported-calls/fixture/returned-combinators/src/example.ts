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

export async function releasedInFinally() {
  const client = await pool.connect();
  try {
    const pending = schedule();
    return Promise.all([pending]);
  } finally {
    client.release();
  }
}

export async function suspendedInFinally() {
  const client = await pool.connect();
  try {
    const pending = schedule();
    return Promise.all([pending]);
  } finally {
    await 0;
    client.release();
  }
}

export async function returnedByHandler() {
  return withTransaction(pool, async () => {
    const pending = schedule();
    return Promise.resolve().then(() => pending);
  });
}

export async function handlerParameter() {
  return withTransaction(pool, async () => {
    const pending = schedule();
    return Promise.resolve(1).then(pending => pending);
  });
}

export async function spreadBatch(format) {
  return withTransaction(pool, async () => {
    const pending = schedule();
    const batch = [pending];
    return Promise.all([...batch]).then(format);
  });
}

export async function unrelatedSpread(format, batch) {
  return withTransaction(pool, async () => {
    const pending = schedule();
    return Promise.all([...batch]).then(format);
  });
}

export async function conditionalRelease(done) {
  const client = await pool.connect();
  try {
    const pending = schedule();
    return Promise.all([pending]);
  } finally {
    if (done) client.release();
  }
}

export async function returnedByFunction() {
  return withTransaction(pool, async () => {
    const pending = schedule();
    return Promise.resolve().then(function () {
      return pending;
    });
  });
}
