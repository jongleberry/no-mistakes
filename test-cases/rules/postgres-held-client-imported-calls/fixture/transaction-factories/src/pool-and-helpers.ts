import { startExternalTransaction } from "@example/tx-kit";
import { beginTransaction, borrowClient, pool, writeAudit, type TxHandle } from "./db";
import { notifyWithTx, updateLineWithTx } from "./helpers";

async function sameFileNotify(query: TxHandle, orderId: string) {
  await query("UPDATE orders SET synced = true WHERE id = $1", [orderId]);
  await fetch("https://example.invalid/sync/" + orderId);
}

async function sameFileQuery(query: TxHandle, orderId: string) {
  await query("UPDATE orders SET synced = true WHERE id = $1", [orderId]);
}

export async function poolWriteInsideTx(orderId: string) {
  await using query = await beginTransaction();
  await query("UPDATE orders SET state = 'done' WHERE id = $1", [orderId]);
  await pool.query("INSERT INTO order_audit (order_id) VALUES ($1)", [orderId]);
  await writeAudit(orderId);
  await query.commit();
}

export async function poolWriteAfterCommitClean(orderId: string) {
  await using query = await beginTransaction();
  await query("UPDATE orders SET state = 'done' WHERE id = $1", [orderId]);
  await query.commit();
  await pool.query("INSERT INTO order_audit (order_id) VALUES ($1)", [orderId]);
  await writeAudit(orderId);
}

export async function helperExternalCalls(orderId: string) {
  await using query = await beginTransaction();
  await sameFileNotify(query, orderId);
  await notifyWithTx(query, orderId);
  await query.commit();
}

export async function helperQueriesClean(orderId: string) {
  await using query = await beginTransaction();
  await sameFileQuery(query, orderId);
  await updateLineWithTx(query, orderId);
  await query.commit();
}

export async function checkoutHelperImportedPool(orderId: string) {
  const client = await borrowClient(pool);
  await fetch("https://example.invalid/checkout/" + orderId);
  await pool.query("INSERT INTO order_audit (order_id) VALUES ($1)", [orderId]);
  client.release();
}

export async function checkoutHelperClean(orderId: string) {
  const client = await borrowClient(pool);
  await client.query("UPDATE orders SET state = 'done' WHERE id = $1", [orderId]);
  client.release();
  await fetch("https://example.invalid/checkout/" + orderId);
  await pool.query("INSERT INTO order_audit (order_id) VALUES ($1)", [orderId]);
}

export async function externalPackageFactory(orderId: string) {
  await using tx = await startExternalTransaction();
  await tx("SELECT 1");
  await tx.query("SELECT 2");
  await fetch("https://example.invalid/pkg/" + orderId);
  await tx.commit();
}

export async function externalPackageFactoryClean(orderId: string) {
  await using tx = await startExternalTransaction();
  await tx("SELECT 1");
  await tx.query("SELECT 2");
  await tx.commit();
  await fetch("https://example.invalid/pkg/" + orderId);
}
