import { Queue } from "bullmq";

const ordersQueue = new Queue("orders");

export async function enqueuePendingOrders(db: Database) {
  for (const row of await pendingOrders(db, 100)) {
    await ordersQueue.add("create", { id: row.id });
  }
}
