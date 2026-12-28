import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("array");
queue.add("send", {});
queue.add("invoice", {});
new Worker("array", async (job) => {
  if (job.name === SEND) return handle(job.data);
  const result = [enabled ? save(job.data) : 0];
});
