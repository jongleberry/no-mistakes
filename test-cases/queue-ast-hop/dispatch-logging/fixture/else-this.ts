import { Queue, Worker } from "bullmq";

const queue = new Queue("else-this");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-this", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    this.logger.warn("unknown");
  }
});
