import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-state");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-state", async (job) => {
  if (job.name === "send") return send(job.data);
  await job.getState();
});
