import { Queue, Worker } from "bullmq";

const queue = new Queue("common-wrapped-guard");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-wrapped-guard", async (job) => {
  if (job.name === "send") return handle(job.data);
  return ((job.data.dryRun) && save(job.data));
});
