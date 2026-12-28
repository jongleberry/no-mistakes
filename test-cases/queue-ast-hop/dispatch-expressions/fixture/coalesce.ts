import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("coalesce");
queue.add("send", {});
queue.add("invoice", {});
new Worker("coalesce", async (job) => {
  if (job.name === SEND) return handle(job.data);
  return job.data ?? {};
});
