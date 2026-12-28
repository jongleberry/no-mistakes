import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("if-test");
queue.add("send", {});
queue.add("invoice", {});
new Worker("if-test", async (job) => {
  if (job.name === SEND) return handle(job.data);
  if (save(job.data)) return;
});
