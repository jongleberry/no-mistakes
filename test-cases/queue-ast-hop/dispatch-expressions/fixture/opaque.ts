import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("opaque");
queue.add("send", {});
queue.add("invoice", {});
new Worker("opaque", async (job) => {
  if (job.name === SEND) return handle(job.data);
  return enabled || false;
});
