import { Queue, Worker } from "bullmq";

const queue = new Queue("before-deep");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-deep", async (job) => {
  app.deps.logger.error(job.data);
  if (job.name === "send") return send(job.data);
});
