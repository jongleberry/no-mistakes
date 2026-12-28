import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("test");
queue.add("send", {});
queue.add("invoice", {});
new Worker("test", async (job) => {
  if (job.name === SEND) return handle(job.data);
  const ok = (await save(job.data)) ? 1 : 0;
});
