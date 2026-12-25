import {
  beginTransaction,
  query,
  transaction,
  type QueryExecutor,
} from "@example/db";
import { opaqueFactory } from "@other/pkg";
import {
  logRest,
  mutateSecond,
  nestedFnArguments,
  patchNested,
  restTrailing,
  stub,
  stubArgsInObject,
  stubArguments,
  stubArrowArguments,
  stubDestruct,
  stubIndex,
  stubStore,
  touchTx,
} from "../lib/edge_helpers";

let savedCtx: unknown;

export async function renewEach(ids: string[]) {
  let tx = await beginTransaction();
  for (const id of ids) {
    await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
    await tx.commit();
    tx = await beginTransaction();
  }
}

export async function renewOpaque(ids: string[]) {
  let tx = await beginTransaction();
  for (const id of ids) {
    await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
    await tx.commit();
    tx = opaqueFactory();
  }
}

export async function clearInsideLoop(ids: string[]) {
  for (const id of ids) {
    let tx: QueryExecutor | null = await beginTransaction();
    await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
    await tx.commit();
    tx = null;
  }
}

export async function loopLocalWriteAfter(ids: string[]) {
  for (const id of ids) {
    let tx = await beginTransaction();
    await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
    await tx.commit();
    tx = opaqueFactory();
  }
}

export async function loopLocalWriteBefore(ids: string[]) {
  for (const id of ids) {
    let tx = await beginTransaction();
    tx = opaqueFactory();
    await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  }
}

export async function retrySelect() {
  let tx = await beginTransaction();
  for (let i = 0; i < 2; i++) {
    try {
      await tx.query("SELECT 1");
      await tx.commit();
      break;
    } catch {
      await tx.rollback();
      tx = await beginTransaction();
    }
  }
}

export async function retrySelectOpaque() {
  let tx = await beginTransaction();
  for (let i = 0; i < 2; i++) {
    try {
      await tx.query("SELECT 1");
      await tx.commit();
      break;
    } catch {
      await tx.rollback();
      tx = opaqueFactory();
    }
  }
}

export async function afterStubRest() {
  await using tx = await beginTransaction();
  await stub(tx);
  await tx.query("SELECT 1");
}

export async function afterStubIndex() {
  await using tx = await beginTransaction();
  await stubIndex(tx);
  await tx.query("SELECT 1");
}

export async function afterStubDestruct() {
  await using tx = await beginTransaction();
  await stubDestruct(tx);
  await tx.query("SELECT 1");
}

export async function afterStubStore() {
  await using tx = await beginTransaction();
  await stubStore(tx);
  await tx.query("SELECT 1");
}

export async function afterLogRest() {
  await using tx = await beginTransaction();
  await logRest("tag", tx);
  await tx.query("SELECT 1");
}

export async function afterStubArguments() {
  await using tx = await beginTransaction();
  await stubArguments(tx);
  await tx.query("SELECT 1");
}

export async function afterStubArrowArguments() {
  await using tx = await beginTransaction();
  await stubArrowArguments(tx);
  await tx.query("SELECT 1");
}

export async function afterRestTrailing(id: string) {
  await using tx = await beginTransaction();
  await restTrailing(tx, "a", "b");
  await tx.query("SELECT 1");
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
}

export async function afterNestedFnArguments(id: string) {
  await using tx = await beginTransaction();
  await nestedFnArguments(tx);
  await tx.query("SELECT 1");
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
}

export async function afterNestedObject(id: string) {
  await using tx = await beginTransaction();
  const ctx = { id, tx };
  const job = { ctx };
  await patchNested(job);
  await tx.query("SELECT 1");
}

export async function afterStoredObject(id: string) {
  await using tx = await beginTransaction();
  const ctx = { id, tx };
  savedCtx = ctx;
  await tx.query("SELECT 1");
}

export async function afterConditionalSecond(on: boolean) {
  await using tx = await beginTransaction();
  await mutateSecond(tx, on ? tx : null);
  await tx.query("SELECT 1");
}

export async function afterPlainCtxHelper(id: string) {
  await using tx = await beginTransaction();
  const ctx = { id, tx };
  await touchTx(ctx);
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
}

export async function afterQuerySpreadOptions(
  id: string,
  extraOpts: Record<string, unknown>,
) {
  await using tx = await beginTransaction();
  await query("SELECT 1", [], { ...extraOpts, query: tx });
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
}

export async function afterQueryConditionalOptions(id: string, on: boolean) {
  await using tx = await beginTransaction();
  await query("SELECT 1", [], on ? { query: tx } : {});
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
}

export async function afterQueryMethodOptions(id: string) {
  await using tx = await beginTransaction();
  await query("SELECT 1", [], { query: tx, onRow() {} });
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
}

export async function afterOverriddenCtxSpread(
  id: string,
  extraOpts: Record<string, unknown>,
) {
  await using tx = await beginTransaction();
  const ctx = { id, tx, ...extraOpts };
  await touchTx(ctx);
  await tx.query("SELECT 1");
}

export function keepSavedCtx() {
  return savedCtx;
}

export async function callbackLoopOpaque(ids: string[]) {
  for (const id of ids) {
    void id;
    await transaction(async (tx) => {
      for (let i = 0; i < 2; i++) {
        await tx.query("SELECT 1");
        tx = opaqueFactory();
      }
    });
  }
}

export async function afterArgsInObject() {
  await using tx = await beginTransaction();
  await stubArgsInObject(tx);
  await tx.query("SELECT 1");
}

export async function afterMutatedCtxProperty(
  id: string,
  other: QueryExecutor,
) {
  await using tx = await beginTransaction();
  const ctx = { id, tx };
  ctx.tx = other;
  await touchTx(ctx);
  await tx.query("SELECT 1");
}
