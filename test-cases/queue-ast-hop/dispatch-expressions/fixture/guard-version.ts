import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("guard-version");
queue.add("send", {});
queue.add("invoice", {});
new Worker("guard-version", async (job) => {
  if (job.data.v !== 2) throw new Error("version");
  if (job.name === SEND) return handle(job.data);
  return save(job.data);
});
