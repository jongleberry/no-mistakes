import { Queue, Worker } from "bullmq";

const queue = new Queue("else-status");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-status", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    service.updateProgress(50);
  }
});
