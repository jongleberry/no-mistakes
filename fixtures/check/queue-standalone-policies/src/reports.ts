import { Queue } from "bullmq";
import { keepFailed } from "./retention";

export const reportsQueue = new Queue("reports");

export async function enqueueReport(id: string) {
  await reportsQueue.add("render", { id }, { removeOnComplete: true, removeOnFail: keepFailed() });
}

export async function requeueFailed() {
  for (const job of await reportsQueue.getFailed()) {
    const next = describe(job);
    await reportsQueue.add("render", next, { removeOnComplete: true, removeOnFail: true });
  }
}

function describe(job: { data: unknown }) {
  return { data: job.data };
}
