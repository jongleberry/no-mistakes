import type { TxHandle } from "./db";

export async function notifyWithTx(query: TxHandle, orderId: string) {
  await query("UPDATE orders SET notified = true WHERE id = $1", [orderId]);
  await fetch("https://example.invalid/orders/" + orderId);
}

export async function updateLineWithTx(query: TxHandle, orderId: string) {
  await query("UPDATE order_lines SET state = 'done' WHERE order_id = $1", [orderId]);
  await query.query("SELECT id FROM order_lines WHERE order_id = $1", [orderId]);
}
