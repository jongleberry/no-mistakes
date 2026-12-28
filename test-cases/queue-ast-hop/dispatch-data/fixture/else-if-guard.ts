import { Queue, Worker } from "bullmq";

const queue = new Queue("else-if-guard");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-if-guard", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    if (job.data.dryRun) await save(job.data);
  }
});
