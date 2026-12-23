import { Queue } from "bullmq";

export const ordersQueue = new Queue("orders");

export async function enqueueOrder(id: string) {
  await ordersQueue.add("create", { id });
}

export async function retryOrder(id: string) {
  const job = await ordersQueue.getJob(id);
  if ((await job?.getState()) === "failed") {
    await job?.retry();
  }
}
