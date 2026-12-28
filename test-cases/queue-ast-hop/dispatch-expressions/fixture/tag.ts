import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("tag");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tag", async (job) => {
  if (job.name === SEND) return handle(job.data);
  store`value ${job.data}`;
});
