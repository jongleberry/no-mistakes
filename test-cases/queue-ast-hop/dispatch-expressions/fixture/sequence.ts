import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("sequence");
queue.add("send", {});
queue.add("invoice", {});
new Worker("sequence", async (job) => {
  if (job.name === SEND) return handle(job.data);
  return (enabled && save(job.data), 1);
});
