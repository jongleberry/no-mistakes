import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-clear");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-clear", async (job) => {
  if (job.name === "send") return send(job.data);
  await job.clearLogs();
});
