import { Queue, Worker } from "bullmq";

const queue = new Queue("before-child-chain");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-child-chain", async (job) => {
  ctx.logger.child({}).child({}).debug(job.name);
  if (job.name === "send") return send(job.data);
});
