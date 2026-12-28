import { Queue, Worker } from "bullmq";

const queue = new Queue("default-logger");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-logger", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      logger.warn("unknown");
  }
});
