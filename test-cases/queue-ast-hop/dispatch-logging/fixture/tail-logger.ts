import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-logger");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-logger", async (job) => {
  if (job.name === "send") return send(job.data);
  logger.warn("unknown");
});
