import { Queue, Worker } from "bullmq";

const queue = new Queue("default-status");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-status", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      service.updateProgress(50);
  }
});
