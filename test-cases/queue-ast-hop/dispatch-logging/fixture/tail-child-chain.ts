import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-child-chain");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-child-chain", async (job) => {
  if (job.name === "send") return send(job.data);
  ctx.logger.child({}).child({}).debug(job.name);
});
