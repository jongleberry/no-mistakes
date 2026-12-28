import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-status");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-status", async (job) => {
  if (job.name === "send") return send(job.data);
  service.updateProgress(50);
});
