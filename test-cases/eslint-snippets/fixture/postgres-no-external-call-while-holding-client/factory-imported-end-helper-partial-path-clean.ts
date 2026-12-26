import { beginTransaction, runWithTransaction } from "./db";
import * as helpers from "./finalize";
import { finalize as closeTx } from "./finalize";
import { send } from "vendor-sdk";

export async function bothBranchesEnd(shouldCommit: boolean) {
  await using query = await beginTransaction();
  if (shouldCommit) {
    await closeTx(query);
  } else {
    await query.rollback();
  }
  await send();
}

export async function reassignedLetUnionCleared(reopen: boolean) {
  let tx = await beginTransaction();
  if (reopen) {
    await tx.rollback();
    tx = await beginTransaction();
  }
  await closeTx(tx);
  await send();
}

export async function namespaceFinalize() {
  await using query = await beginTransaction();
  await helpers.finalize(query);
  await send();
}

export async function aliasedFinalize() {
  await using query = await beginTransaction();
  await closeTx(query);
  await send();
}

export async function callbackFinalize() {
  await runWithTransaction(undefined, async (tx: unknown) => {
    await closeTx(tx);
    await send();
  });
}

export async function awaitedChainFinalize() {
  await using query = await beginTransaction();
  await closeTx(query).then(() => {});
  await send();
}

export async function tryFinalizeCatchRethrows() {
  await using query = await beginTransaction();
  try {
    await closeTx(query);
  } catch (err) {
    throw err;
  }
  await send();
}

export async function tryFinalizeFinallyFallthrough() {
  await using query = await beginTransaction();
  try {
    await closeTx(query);
  } finally {
    void query;
  }
  await send();
}

export async function finalizeFinallyPropagatesRejection() {
  await using query = await beginTransaction();
  await closeTx(query).finally(() => {});
  await send();
}
