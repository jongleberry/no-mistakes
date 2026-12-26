import type { Queue } from "bullmq";

export async function retryByHand(queue: Queue, id: string) {
  const job = await queue.getJob(id);
  if ((await job?.getState()) === "failed") await job?.retry();
}
