import { Queue, Worker } from "bullmq";

const queue = new Queue("before-fatal");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-fatal", async (job) => {
  logger.fatal("unknown");
  if (job.name === "send") return send(job.data);
});
