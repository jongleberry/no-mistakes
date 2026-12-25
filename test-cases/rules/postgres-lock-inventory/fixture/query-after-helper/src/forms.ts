import {
  beginTransaction,
  query,
  transaction,
  type QueryExecutor,
} from "@example/db";
import { opaqueHelper } from "@other/pkg";
import {
  archiveItem,
  archiveWithOptions,
  clobberOptionsQuery,
  clobberQuery,
  returnTransaction,
} from "../lib/items";

async function localArchiveItem(id: string, tx: QueryExecutor) {
  await query("UPDATE items SET archived = true WHERE id = $1", [id], {
    query: tx,
  });
}

async function localClobberQuery(tx: QueryExecutor) {
  tx.query = async () => [];
}

export async function sameFileHelper(id: string) {
  await using tx = await beginTransaction();
  await localArchiveItem(id, tx);
  await tx.query("SELECT 1");
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
}

export async function objectArgumentHelper(id: string) {
  await using tx = await beginTransaction();
  await archiveWithOptions(id, { query: tx });
  await tx.query("SELECT 1");
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
}

export async function configuredExecutorBefore(id: string) {
  await using tx = await beginTransaction();
  await query("SELECT 2", [], { query: tx });
  await tx.query("SELECT 1");
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
}

export async function helperBeforeConfiguredAndHelper(id: string) {
  await using tx = await beginTransaction();
  await archiveItem(id, tx);
  await query("SELECT 1", [], { query: tx });
  await archiveItem(id, tx);
}

export async function cleanHelperInLoop(ids: string[]) {
  await using tx = await beginTransaction();
  for (const id of ids) {
    await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
    await archiveItem(id, tx);
  }
  await tx.query("SELECT 1");
}

export async function dirtyHelperInLoop(ids: string[]) {
  await using tx = await beginTransaction();
  for (const id of ids) {
    await tx.query("SELECT 1");
    await clobberQuery(tx);
  }
}

export async function cleanHelperInBranch(id: string, flag: boolean) {
  await using tx = await beginTransaction();
  if (flag) {
    await archiveItem(id, tx);
  }
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
}

export async function dirtyHelperInBranch(flag: boolean) {
  await using tx = await beginTransaction();
  if (flag) {
    await clobberQuery(tx);
  }
  await tx.query("SELECT 1");
}

export async function txHandedInObjectClean(id: string) {
  await using tx = await beginTransaction();
  const opts = { query: tx };
  await archiveWithOptions(id, opts);
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
}

export async function txHandedInObjectExecutorClean() {
  await using tx = await beginTransaction();
  const opts = { query: tx };
  await query("SELECT 2", [], opts);
  await tx.query("SELECT 1");
}

export async function txHandedInObjectClobber(id: string) {
  await using tx = await beginTransaction();
  const opts = { query: tx };
  await clobberOptionsQuery(opts);
  await tx.query("SELECT 1");
}

export async function txHandedInObjectOpaque() {
  await using tx = await beginTransaction();
  const opts = { query: tx };
  await opaqueHelper(opts);
  await tx.query("SELECT 1");
}

export async function txHandedInObjectDirectWrite(fake: QueryExecutor["query"]) {
  await using tx = await beginTransaction();
  const opts = { query: tx };
  opts.query.query = fake;
  await tx.query("SELECT 1");
}

export async function txReassignedAfterCallToOther(
  id: string,
  other: QueryExecutor,
) {
  await transaction(async (tx) => {
    await archiveItem(id, tx);
    tx = other;
    await tx.query("SELECT 1");
  });
}

export async function txAliasReassignedAfterCallToOther(
  id: string,
  other: QueryExecutor,
) {
  await using tx = await beginTransaction();
  let current = tx;
  await archiveItem(id, current);
  current = other;
  await current.query("SELECT 1");
}

export async function txReassignedAfterCallToKnownTx(id: string) {
  await using tx2 = await beginTransaction();
  await transaction(async (tx) => {
    await archiveItem(id, tx);
    tx = tx2;
    await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

export async function importedClobberTwin() {
  await using tx = await beginTransaction();
  await clobberQuery(tx);
  await tx.query("SELECT 1");
}

export async function localClobberTwin() {
  await using tx = await beginTransaction();
  await localClobberQuery(tx);
  await tx.query("SELECT 1");
}

export async function unreadableHelperTwin(id: string) {
  await using tx = await beginTransaction();
  await opaqueHelper(id, tx);
  await tx.query("SELECT 1");
}

export async function returnedTxTwin() {
  await using tx = await beginTransaction();
  await returnTransaction(tx);
  await tx.query("SELECT 1");
}
