import { Queue } from "bullmq";

const ordersQueue = new Queue("orders");

export async function backfill(id: string) {
  // no-mistakes-disable-next-line queues-check: one-off migration script
  await ordersQueue.add("backfill", { id });
}

export async function repair(id: string) {
  const job = await ordersQueue.getJob(id);
  // no-mistakes-disable-next-line queues-check: operator repair endpoint
  if ((await job?.getState()) === "failed") {
    await job?.retry();
  }
}
