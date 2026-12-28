import { Queue, Worker } from "bullmq";

const queue = new Queue("before-logger");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-logger", async (job) => {
  logger.warn("unknown");
  if (job.name === "send") return send(job.data);
});
