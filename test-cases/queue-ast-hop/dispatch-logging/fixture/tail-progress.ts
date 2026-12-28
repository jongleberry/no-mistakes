import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-progress");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-progress", async (job) => {
  if (job.name === "send") return send(job.data);
  await job.updateProgress(50);
});
