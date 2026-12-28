import { Queue, Worker } from "bullmq";

const queue = new Queue("common-short-circuit");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-short-circuit", async (job) => {
  if (job.name === "send") return handle(job.data);
  return enabled && save(job.data);
});
