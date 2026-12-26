import type { Queue } from "bullmq";

export async function retryFailed(queue: Queue, id: string) {
  const job = await queue.getJob(id);
  if ((await job?.getState()) === "failed") await job?.retry();
}

export async function readState(queue: Queue, id: string) {
  const job = await queue.getJob(id);
  return job?.getState();
}
