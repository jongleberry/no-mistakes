import { Queue, Worker } from "bullmq";

const queue = new Queue("before-child");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-child", async (job) => {
  logger.child({ id: job.id }).warn("unknown");
  if (job.name === "send") return send(job.data);
});
