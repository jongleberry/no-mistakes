import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("template");
queue.add("send", {});
queue.add("invoice", {});
new Worker("template", async (job) => {
  if (job.name === SEND) return handle(job.data);
  return `value ${enabled && save(job.data)}`;
});
