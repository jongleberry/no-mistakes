import { Queue, Worker } from "bullmq";

const queue = new Queue("before-state");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-state", async (job) => {
  await job.getState();
  if (job.name === "send") return send(job.data);
});
