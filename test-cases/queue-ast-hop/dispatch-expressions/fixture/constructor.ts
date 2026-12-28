import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("constructor");
queue.add("send", {});
queue.add("invoice", {});
new Worker("constructor", async (job) => {
  if (job.name === SEND) return handle(job.data);
  const item = new Task(job.data);
});
