import { Queue, Worker } from "bullmq";

const queue = new Queue("common-payload-guard");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-payload-guard", async (job) => {
  if (job.name === "send") return handle(job.data);
  return job.data.dryRun && save(job.data);
});
