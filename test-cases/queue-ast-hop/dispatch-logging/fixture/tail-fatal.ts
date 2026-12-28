import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-fatal");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-fatal", async (job) => {
  if (job.name === "send") return send(job.data);
  logger.fatal("unknown");
});
