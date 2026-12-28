import { Queue, Worker } from "bullmq";

const queue = new Queue("else-progress");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-progress", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    await job.updateProgress(50);
  }
});
