import { Queue, Worker } from "bullmq";

const queue = new Queue("before-this");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-this", async (job) => {
  this.logger.warn("unknown");
  if (job.name === "send") return send(job.data);
});
