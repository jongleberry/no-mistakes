import { Queue, Worker } from "bullmq";

const queue = new Queue("common-ternary");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-ternary", async (job) => {
  if (job.name === "send") return handle(job.data);
  return enabled ? save(job.data) : undefined;
});
