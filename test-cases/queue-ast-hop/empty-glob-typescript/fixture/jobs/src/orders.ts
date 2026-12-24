import { mailQueue } from "./queues";

export function createOrder(orderId: string) {
  return mailQueue.add("sendReceipt", { orderId });
}
