import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-optional");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-optional", async (job) => {
  if (job.name === "send") return send(job.data);
  ctx.logger?.warn("unknown");
});
