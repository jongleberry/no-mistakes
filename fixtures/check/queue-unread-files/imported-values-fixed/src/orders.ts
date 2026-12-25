import { Queue } from "bullmq";
import { log } from "@shop/log";

export const ordersQueue = new Queue("orders");

export async function placeOrder(id: string) {
  log.info("order", id);
  await ordersQueue.add("place", { id });
}
