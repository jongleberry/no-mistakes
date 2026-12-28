import { Queue, Worker } from "bullmq";

const queue = new Queue("before-status");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-status", async (job) => {
  service.updateProgress(50);
  if (job.name === "send") return send(job.data);
});
