import { Queue, Worker } from "bullmq";

const queue = new Queue("before-known-whole");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-known-whole", async (job) => {
  logger.warn(job);
  if (job.name === "send") return send(job.data);
});
