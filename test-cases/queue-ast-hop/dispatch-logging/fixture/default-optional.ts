import { Queue, Worker } from "bullmq";

const queue = new Queue("default-optional");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-optional", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      ctx.logger?.warn("unknown");
  }
});
