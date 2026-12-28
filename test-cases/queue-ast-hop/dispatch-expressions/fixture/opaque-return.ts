import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("opaque-return");
queue.add("send", {});
queue.add("invoice", {});
new Worker("opaque-return", async (job) => {
  if (job.name === SEND) return handle(job.data);
  return 42;
});
