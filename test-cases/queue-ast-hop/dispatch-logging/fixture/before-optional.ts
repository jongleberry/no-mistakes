import { Queue, Worker } from "bullmq";

const queue = new Queue("before-optional");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-optional", async (job) => {
  ctx.logger?.warn("unknown");
  if (job.name === "send") return send(job.data);
});
