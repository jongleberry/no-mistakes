import { beginHeld } from "@acme/db";

export async function optionalRollback() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction?.rollback();
  }
}

export async function optionalRollbackCall() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback?.();
  }
}

export async function customEnding() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.finish();
  }
}

export async function customEndingThenRollback() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction.finish();
  } finally {
    await transaction.rollback();
  }
}

export async function commitMethod() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction.commit();
  } finally {
    await transaction.rollback();
  }
}

export async function optionalCommit() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction?.commit();
  } finally {
    await transaction.rollback();
  }
}

export async function computedCommit() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction["commit"]();
  } finally {
    await transaction.rollback();
  }
}

export async function commitStatement() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction("COMMIT");
  } finally {
    await transaction.rollback();
  }
}

export async function endStatement() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction("END");
  } finally {
    await transaction.rollback();
  }
}

export async function commitAfterSemicolon() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction.query("SELECT 1; COMMIT");
  } finally {
    await transaction.rollback();
  }
}

export async function clientCommit() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction.client.query("COMMIT");
  } finally {
    await transaction.rollback();
  }
}

export async function aliasCommit() {
  const transaction = await beginHeld();
  const { client } = transaction;
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await client.query("COMMIT");
  } finally {
    await transaction.rollback();
  }
}

export async function unreadableStatement(next: string) {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction(next);
  } finally {
    await transaction.rollback();
  }
}

export async function unreadableQueryMethod(next: string) {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction.query(next);
  } finally {
    await transaction.rollback();
  }
}

export async function unreadableClientQuery(next: string) {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction.client.query(next);
  } finally {
    await transaction.rollback();
  }
}

export async function unparsedStatement() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction("NOT VALID SQL ((");
  } finally {
    await transaction.rollback();
  }
}

export async function commitBeforeWrite() {
  const transaction = await beginHeld();
  await transaction("COMMIT");
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function notAwaited() {
  const transaction = beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function catchOnlyRollback() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } catch {
    await transaction.rollback();
  }
}

export async function oneBranchRollback(done: boolean) {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    if (done) await transaction.rollback();
  }
}

export async function straightLineWithoutFinally() {
  const transaction = await beginHeld();
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
  await transaction.rollback();
}

export async function writeAfterRollback() {
  const transaction = await beginHeld();
  await transaction.rollback();
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
}

export async function breakBeforeRollback(ids: number[]) {
  for (const id of ids) {
    const transaction = await beginHeld();
    await transaction("EXPLAIN ANALYZE DELETE FROM users WHERE id = $1", [id]);
    if (id > 0) break;
    await transaction.rollback();
  }
}

export async function commitInOneBranch(done: boolean) {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    if (done) await transaction.commit();
  } finally {
    await transaction.rollback();
  }
}

export async function returnBeforeRollback(skip: boolean) {
  const transaction = await beginHeld();
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
  if (skip) return;
  await transaction.rollback();
}

export async function rollbackOnOtherHandle() {
  const transaction = await beginHeld();
  const other = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await other.rollback();
  }
}

export async function savepointRollback() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction("ROLLBACK TO SAVEPOINT before_plan");
  }
}

export async function commitAndChain() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction("COMMIT AND CHAIN");
  } finally {
    await transaction.rollback();
  }
}

export async function commitPrepared() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction("ROLLBACK PREPARED 'plan'");
  }
}

export async function commitThenRollbackThrows() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction.commit();
    throw new Error("done");
  } finally {
    await transaction.rollback();
  }
}

export async function taggedCall() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction`COMMIT`;
  } finally {
    await transaction.rollback();
  }
}
