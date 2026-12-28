import { Queue, Worker } from "bullmq";

const queue = new Queue("default-child-chain");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-child-chain", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      ctx.logger.child({}).child({}).debug(job.name);
  }
});
