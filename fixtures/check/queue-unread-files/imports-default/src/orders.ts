import { Queue } from "bullmq";
import { log } from "@shop/log";

const ordersQueue = new Queue("orders");

export default ordersQueue;

export async function placeOrder(id: string) {
  log.info("order", id);
  await ordersQueue.add("place", { id });
}
