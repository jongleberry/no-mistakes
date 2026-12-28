import { Queue, Worker } from "bullmq";

const queue = new Queue("else-active");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-active", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    await job.isActive();
  }
});
