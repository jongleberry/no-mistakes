import { Queue, Worker } from "bullmq";

const queue = new Queue("common-if-guard");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-if-guard", async (job) => {
  if (job.name === "send") return handle(job.data);
  if (job.data.dryRun) await save(job.data);
});
