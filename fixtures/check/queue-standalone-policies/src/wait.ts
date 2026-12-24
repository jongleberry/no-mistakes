import { Queue, Worker } from "bullmq";

const thumbnails = new Queue("thumbnails", {
  defaultJobOptions: { removeOnComplete: true, removeOnFail: 100 },
});

export async function renderNow(id: string) {
  return thumbnails.addAndWait("render", { id });
}

export const worker = new Worker("archive", async (job) => {
  if (job.name === "store") {
    await worker.rateLimit(1000);
  }
});
