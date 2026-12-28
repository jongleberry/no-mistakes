import { Queue, Worker } from "bullmq";

const queue = new Queue("else-logger");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-logger", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    logger.warn("unknown");
  }
});
