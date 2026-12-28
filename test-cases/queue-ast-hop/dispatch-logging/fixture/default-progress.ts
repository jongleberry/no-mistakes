import { Queue, Worker } from "bullmq";

const queue = new Queue("default-progress");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-progress", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      await job.updateProgress(50);
  }
});
