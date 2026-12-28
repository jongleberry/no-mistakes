import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-active");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-active", async (job) => {
  if (job.name === "send") return send(job.data);
  await job.isActive();
});
