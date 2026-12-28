import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("conditional-data");
queue.add("send", {});
queue.add("invoice", {});
new Worker("conditional-data", async (job) => {
  if (job.name === SEND) return handle(job.data);
  return enabled && job.data;
});
