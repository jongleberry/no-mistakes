import { Queue, Worker } from "bullmq";

const queue = new Queue("default-this");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-this", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      this.logger.warn("unknown");
  }
});
