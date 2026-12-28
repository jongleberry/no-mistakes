import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("or");
queue.add("send", {});
queue.add("invoice", {});
new Worker("or", async (job) => {
  if (job.name === SEND) return handle(job.data);
  return job.data || {};
});
