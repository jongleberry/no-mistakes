import { Queue, Worker } from "bullmq";

const queue = new Queue("default-known-whole");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-known-whole", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      logger.warn(job);
  }
});
