import { query, runWithTransaction, sql, write } from '@example/db';
import { finishTransaction, ignoreExecutor, lockAcrossCommit, observe, opaqueExecutor, prepareTransaction, runWithTransaction as relativeTransaction, writeAcrossCommit } from './db/helpers.mjs';

const update = async (id, options) =>
  write(sql`UPDATE items SET active = true WHERE id = ${id}`, options);
const pass = (_executor) => true;
declare function opaque(executor: unknown): Promise<void>;
declare const registry: { register(guard: string): void };

export async function run(id: number, guard: string) {
  await runWithTransaction(async (q) => {
    const lock = sql`SELECT id FROM items WHERE id = ${id} FOR UPDATE`;
    await q(lock);
    const statement = sql`UPDATE items SET active = true WHERE id = ${id}`;
    await q(statement);
    await pass(q);
    registry.register(guard);
  });

  await runWithTransaction(async (q) => {
    const lock = 'SELECT id FROM items WHERE id = 21 FOR UPDATE';
    await q(lock); // distinct literal keys
    const statement = 'UPDATE items SET active = true WHERE id = 22';
    await q(statement);
  });

  await runWithTransaction(async (q) => {
    await q('SELECT id FROM items WHERE id = $1 FOR UPDATE', [id]);
    await update(id, { query: q });
  });

  await runWithTransaction(async (q) => {
    await opaque(q);
  });
  await query('SELECT id FROM items WHERE id = 1 FOR UPDATE');

  await relativeTransaction(async (q) => {
    const lock = sql`SELECT id FROM items WHERE id = ${id} FOR UPDATE`;
    await q(lock);
    await ignoreExecutor(q);
    await observe(q);
    const statement = sql`UPDATE items SET active = true WHERE id = ${id}`;
    await q(statement);
  });

  await relativeTransaction(async (q) => {
    await ignoreExecutor(q);
    await q('SELECT id FROM items WHERE id = 2 FOR UPDATE');
  });

  await relativeTransaction(async (q) => {
    await opaqueExecutor(q);
    await q('SELECT id FROM items WHERE id = 3 FOR UPDATE');
  });

  await relativeTransaction(async (q) => {
    await finishTransaction(q);
    await q('SELECT id FROM items WHERE id = 4 FOR UPDATE');
  });
  await runWithTransaction(async (q) => {
    await shadowedHelper(q);
  });
  await runWithTransaction(async (q) => {
    await rollBack(q);
    await q('SELECT id FROM items WHERE id = 6 FOR UPDATE');
  });
  await relativeTransaction(async (q) => {
    await writeAcrossCommit(q);
  });
  await relativeTransaction(async (q) => {
    await prepareTransaction(q);
    await q('SELECT id FROM items WHERE id = 8 FOR UPDATE');
  });
}

async function rollBack(executor) {
  await executor('ROLLBACK');
  await executor('SELECT id FROM items WHERE id = 6 FOR UPDATE');
}

function lockLeaf(executor) {
  return executor('SELECT id FROM items WHERE id = 5 FOR UPDATE');
}

function shadowedHelper(executor) {
  return lockLeaf(executor);
  function lockLeaf(_executor) {
    return true;
  }
}

export async function escapeBeforeWrite() {
  await runWithTransaction(async (q) => {
    await q('SELECT id FROM items WHERE id = 9 FOR UPDATE');
    await opaque(q); // executor escape before write
    await q('UPDATE items SET active = true WHERE id = 9');
    await q('SELECT id FROM items WHERE id = 9 FOR UPDATE'); // after opaque call
  });
}

async function finishAfterArgument(executor, _result) {
  await executor('COMMIT');
}

export async function commitAfterLockArgument() {
  await runWithTransaction(async (q) => {
    await q('UPDATE items SET active = true WHERE id = 10');
    await finishAfterArgument(q, await q('SELECT id FROM items WHERE id = 10 FOR UPDATE'));
    await q('SELECT id FROM items WHERE id = 11 FOR UPDATE'); // after commit
  });
}

export async function commitInsideLockArgument(id: number) {
  await relativeTransaction(async (q) => {
    await q('SELECT id FROM items WHERE id = $1 FOR UPDATE', [(await finishTransaction(q), id)]);
  });
  await runWithTransaction(async (q) => {
    await q('SELECT id FROM items WHERE id = $1 FOR UPDATE', [(await finishAfterArgument(q, id), id)]);
  });
}

export async function sameExecutorInMultipleParameters() {
  await relativeTransaction(async (q) => {
    await lockAcrossCommit(q, q);
  });
}

export async function directCommitInRelativeCallback() {
  await relativeTransaction(async (q) => {
    await q('SELECT id FROM items WHERE id = 14 FOR UPDATE');
    await q('COMMIT WORK');
    await q('UPDATE items SET active = true WHERE id = 14');
    await q('SELECT id FROM items WHERE id = 15 FOR UPDATE');
  });
}

async function lockLocally(executor, id) {
  await executor('SELECT id FROM items WHERE id = $1 FOR UPDATE', [id]);
}

async function writeLocally(executor, id) {
  await executor('UPDATE items SET active = true WHERE id = $1', [id]);
}

export async function sameFileHelpersInsideRelativeCallback() {
  await relativeTransaction(async (q) => {
    await lockLocally(q, 16);
    await writeLocally(q, 16);
    await lockLocally(q, 17);
    await writeLocally(q, 18);
  });
}

export async function directCommitInConfiguredCallback() {
  await runWithTransaction(async (q) => {
    await q('COMMIT WORK');
    await q('SELECT id FROM items WHERE id = 19 FOR UPDATE');
  });
}

export async function commitRoutedThroughOptions() {
  await runWithTransaction(async (q) => {
    await write('COMMIT', { query: q });
    await q('SELECT id FROM items WHERE id = 20 FOR UPDATE');
  });
}

export async function optionsCommitInsideArgument(id: number) {
  await runWithTransaction(async (q) => {
    await q('SELECT id FROM items WHERE id = $1 FOR UPDATE', [(await write('COMMIT', { query: q }), id)]);
  });
}

export async function chainedCommitInRelativeCallback() {
  await relativeTransaction(async (q) => {
    await q('UPDATE items SET active = true WHERE id = 23');
    await q('COMMIT AND CHAIN');
    await q('SELECT id FROM items WHERE id = 23 FOR UPDATE');
  });
}

export async function uncalledClosureWithCommitHelper() {
  await runWithTransaction(async (q) => {
    const finishLater = async () => {
      await finishAfterArgument(q, 0);
    };
    void finishLater;
    await q('SELECT id FROM items WHERE id = 24 FOR UPDATE');
    await q('UPDATE items SET active = true WHERE id = 24');
  });
}


export async function directPrepareTransaction() {
  await runWithTransaction(async (q) => {
    await q("PREPARE TRANSACTION 'queued'");
    await q('SELECT id FROM items WHERE id = 25 FOR UPDATE');
  });
}
