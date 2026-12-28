import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-known-whole");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-known-whole", async (job) => {
  if (job.name === "send") return send(job.data);
  logger.warn(job);
});
