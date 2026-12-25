import { Queue } from "bullmq";

const queue = new Queue("module-control");

export async function create(id: string) {
  await queue.add("create", { id });
}

export async function retry(id: string) {
  const job = await queue.getJob(id);
  if (await job?.isFailed()) await job.retry();
}
