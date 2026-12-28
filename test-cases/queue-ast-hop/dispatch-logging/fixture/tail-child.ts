import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-child");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-child", async (job) => {
  if (job.name === "send") return send(job.data);
  logger.child({ id: job.id }).warn("unknown");
});
