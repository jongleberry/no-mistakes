import { Queue, Worker } from "bullmq";

const queue = new Queue("common-nested-guard");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-nested-guard", async (job) => {
  if (job.name === "send") return handle(job.data);
  return { saved: job.data.dryRun && save(job.data) };
});
