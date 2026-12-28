import { Queue, Worker } from "bullmq";
import { CHECKED } from "./names";

const queue = new Queue("satisfies-guard");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("satisfies-guard", async (job) => {
  if (job.name !== CHECKED) return;
  return save(job.data);
});
