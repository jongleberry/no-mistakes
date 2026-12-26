import { Queue } from "bullmq";

const mailQueue = new Queue("mail");

export function createOrder(orderId: string) {
  return mailQueue.add("sendReceipt", { orderId });
}
