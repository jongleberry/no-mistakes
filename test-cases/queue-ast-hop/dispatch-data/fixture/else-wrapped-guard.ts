import { Queue, Worker } from "bullmq";

const queue = new Queue("else-wrapped-guard");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-wrapped-guard", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    return ((job.data.dryRun) && save(job.data));
  }
});
