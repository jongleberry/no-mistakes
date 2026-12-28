import { Queue, Worker } from "bullmq";

const queue = new Queue("before-active");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-active", async (job) => {
  await job.isActive();
  if (job.name === "send") return send(job.data);
});
