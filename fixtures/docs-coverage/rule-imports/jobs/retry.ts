import { Queue } from "bullmq";

const ordersQueue = new Queue("orders");

export async function retryOrder(id: string) {
  const job = await ordersQueue.getJob(id);
  if (job && (await job.getState()) === "failed") {
    await job.retry();
  }
}
