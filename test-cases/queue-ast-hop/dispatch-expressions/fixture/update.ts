import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("update");
queue.add("send", {});
queue.add("invoice", {});
new Worker("update", async (job) => {
  if (job.name === SEND) return handle(job.data);
  attempts++;
});
