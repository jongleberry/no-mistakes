import { Queue, Worker } from "bullmq";

const queue = new Queue("else-child-chain");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-child-chain", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    ctx.logger.child({}).child({}).debug(job.name);
  }
});
