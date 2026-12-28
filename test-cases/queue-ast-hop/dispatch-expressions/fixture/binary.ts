import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("binary");
queue.add("send", {});
queue.add("invoice", {});
new Worker("binary", async (job) => {
  if (job.name === SEND) return handle(job.data);
  return (enabled && save(job.data)) === true;
});
