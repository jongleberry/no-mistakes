import { Queue, Worker } from "bullmq";

const queue = new Queue("else-known-whole");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-known-whole", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    logger.warn(job);
  }
});
