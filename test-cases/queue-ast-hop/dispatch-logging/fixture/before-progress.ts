import { Queue, Worker } from "bullmq";

const queue = new Queue("before-progress");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-progress", async (job) => {
  await job.updateProgress(50);
  if (job.name === "send") return send(job.data);
});
