import { beginHeld, beginUnlisted } from "@acme/db";

export async function computedRollback() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction["rollback"]();
  }
}

export async function templateComputedRollback() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction[`rollback`]();
  }
}

export async function wrappedHandle() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await (transaction as { rollback(): Promise<void> })!.rollback();
  }
}

export async function lowerCaseStatement() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction("rollback;");
  }
}

export async function queryMethodStatement() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.query(`ROLLBACK`);
  }
}

export async function queryConfigStatement() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.query({ text: "ROLLBACK" });
  }
}

export async function computedClient() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction["client"].query("ROLLBACK");
  }
}

export async function aliasedClient() {
  const transaction = await beginHeld();
  const client = transaction.client;
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function destructuredClient() {
  const transaction = await beginHeld();
  const { client } = transaction;
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function renamedClient() {
  const transaction = await beginHeld();
  const { client: connection } = transaction;
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await connection.query("ROLLBACK");
  }
}

export async function readsBeforeAndAfter() {
  const transaction = await beginHeld();
  await transaction.query("SELECT $1::int", [1]);
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction("SELECT count(*) FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function commitAfterRollback() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction.rollback();
    await transaction.commit();
  } finally {
    await transaction.rollback();
  }
}

export async function typeQuery() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    const unused: typeof transaction | undefined = undefined;
  } finally {
    await transaction.rollback();
  }
}

export async function wrappedFactory() {
  const transaction = (await beginHeld())!;
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function letBinding() {
  let transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function bothBranches(early: boolean) {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } catch (error) {
    await transaction.rollback();
    throw error;
  }
  if (early) {
    await transaction.rollback();
    return;
  }
  await transaction("ROLLBACK");
}

export async function returnedRollback() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    return transaction.rollback();
  }
}

export async function handlePerItem(ids: number[]) {
  for (const id of ids) {
    const transaction = await beginHeld();
    try {
      await transaction("EXPLAIN ANALYZE DELETE FROM users WHERE id = $1", [id]);
    } finally {
      await transaction.rollback();
    }
  }
}

export async function abortStatement() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction("ABORT");
  }
}

export async function optionalWrite() {
  const transaction = await beginHeld();
  try {
    await transaction?.("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function severalDeclarators() {
  const limit = 1,
    transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users WHERE id = $1", [limit]);
  } finally {
    await transaction.rollback();
  }
}
