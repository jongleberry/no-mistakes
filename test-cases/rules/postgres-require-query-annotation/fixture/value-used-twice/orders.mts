import { write } from '@app/db'
import sql from 'sql-template-strings'

export async function cancelOrder(orderId: string, userId: string) {
  await write(sql`/* cancelOrder */
    UPDATE orders
    SET cancelled_at = NOW(), cancelled_by_id = ${userId}
    WHERE id = ${orderId} AND user_id = ${userId}
  `)
}

export async function transferOrder(order: { id: string; ownerId: string }) {
  await write(sql`/* transferOrder */
    UPDATE orders
    SET user_id = ${order.ownerId}, transferred_by_id = ${order.ownerId}
    WHERE id = ${order.id}
  `)
}

export async function deleteOrder(orderId: string) {
  // finding: the statement has no annotation, and its value is used twice.
  await write(sql`DELETE FROM orders WHERE id = ${orderId} OR parent_id = ${orderId}`)
}

export async function restoreOrder(orderId: string) {
  // finding: the statement has no annotation, and its value is used once.
  await write(sql`UPDATE orders SET cancelled_at = NULL WHERE id = ${orderId}`)
}
