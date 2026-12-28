import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("computed");
queue.add("send", {});
queue.add("invoice", {});
new Worker("computed", async (job) => {
  if (job.name === SEND) return handle(job.data);
  return values[enabled && save(job.data)];
});
