import { Queue, Worker } from "bullmq";
import { UNKNOWN } from "./names";

const queue = new Queue("unknown");
queue.add("invoice", {});
new Worker("unknown", async (job) => {
  if (job.name === UNKNOWN) return;
  return save(job.data);
});
