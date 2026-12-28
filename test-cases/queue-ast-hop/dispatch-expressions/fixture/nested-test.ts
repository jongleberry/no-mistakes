import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("nested-test");
queue.add("send", {});
queue.add("invoice", {});
new Worker("nested-test", async (job) => {
  if (job.name === SEND) return handle(job.data);
  const ok = { value: save(job.data) ? 1 : 0 };
});
