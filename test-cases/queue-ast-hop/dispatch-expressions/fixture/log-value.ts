import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("log-value");
queue.add("send", {});
queue.add("invoice", {});
new Worker("log-value", async (job) => {
  if (job.name === SEND) return handle(job.data);
  return console.log(job.data);
});
