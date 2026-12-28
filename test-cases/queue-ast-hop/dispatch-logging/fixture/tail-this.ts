import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-this");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-this", async (job) => {
  if (job.name === "send") return send(job.data);
  this.logger.warn("unknown");
});
