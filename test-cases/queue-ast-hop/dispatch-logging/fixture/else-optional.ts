import { Queue, Worker } from "bullmq";

const queue = new Queue("else-optional");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-optional", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    ctx.logger?.warn("unknown");
  }
});
