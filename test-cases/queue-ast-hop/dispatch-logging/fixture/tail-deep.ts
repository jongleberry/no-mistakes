import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-deep");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-deep", async (job) => {
  if (job.name === "send") return send(job.data);
  app.deps.logger.error(job.data);
});
