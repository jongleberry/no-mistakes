import { Queue, Worker } from "bullmq";

const queue = new Queue("else-payload-guard");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-payload-guard", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    return job.data.dryRun && save(job.data);
  }
});
