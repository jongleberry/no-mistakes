import { Queue, Worker } from "bullmq";

const queue = new Queue("before-clear");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-clear", async (job) => {
  await job.clearLogs();
  if (job.name === "send") return send(job.data);
});
