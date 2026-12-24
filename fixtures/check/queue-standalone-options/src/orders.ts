import { Queue, type JobsOptions } from "bullmq";

export const ordersQueue = new Queue("orders");

export async function placeOrder(id: string) {
  await ordersQueue.add("place", { id });
}

export async function refundOrder(id: string) {
  await ordersQueue.add("refund", { id }, { attempts: 5 });
}

export async function importOrder(id: string, options: JobsOptions) {
  await ordersQueue.add("import", { id }, options);
}

export async function backfillOrder(id: string) {
  // no-mistakes-disable-next-line queues-check: run once by hand
  await ordersQueue.add("backfill", { id });
}
