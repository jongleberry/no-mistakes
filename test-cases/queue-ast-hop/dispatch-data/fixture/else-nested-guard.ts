import { Queue, Worker } from "bullmq";

const queue = new Queue("else-nested-guard");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-nested-guard", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    return { saved: job.data.dryRun && save(job.data) };
  }
});
