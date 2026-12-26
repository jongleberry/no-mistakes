import { beginTransaction } from "@example/db";

export async function tableLockInDestructured() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ query }: any) => {
    await query("LOCK TABLE line_items IN SHARE MODE");
  });
}

export async function advisoryLockInDestructured() {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ query }: any) => {
    await query("SELECT pg_advisory_xact_lock(42)");
  });
}

export async function rowLockInDestructured(orderId: string) {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ query }: any) => {
    await query("SELECT id FROM orders WHERE id = $1 FOR UPDATE", [orderId]);
  });
}

export async function rowLockTaggedTemplateInDestructured(orderId: string) {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ query }: any) => {
    await query`SELECT id FROM orders WHERE id = ${orderId} FOR UPDATE`;
  });
}

export async function readInDestructuredClean(itemId: string) {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ query }: any) => {
    await query("SELECT id FROM line_items WHERE id = $1", [itemId]);
  });
}

export async function readTaggedTemplateClean(itemId: string) {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ query }: any) => {
    await query`SELECT id FROM line_items WHERE id = ${itemId}`;
  });
}

export async function updateInDestructuredClean(itemId: string) {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async ({ query }: any) => {
    await query("UPDATE line_items SET ready = true WHERE id = $1", [itemId]);
  });
}
