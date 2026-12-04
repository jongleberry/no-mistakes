import { Queue, Worker } from "bullmq";

const widgets = new Queue("widgets");
new Worker("widgets", async () => {});

export async function retryFailed(id: string) {
  const job = await widgets.getJob(id);
  return job?.id;
}
