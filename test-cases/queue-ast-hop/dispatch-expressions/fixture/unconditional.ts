import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("unconditional");
queue.add("send", {});
queue.add("invoice", {});
new Worker("unconditional", async (job) => {
  if (job.name === SEND) return handle(job.data);
  const result = [save(job.data), enabled && backup()];
});
