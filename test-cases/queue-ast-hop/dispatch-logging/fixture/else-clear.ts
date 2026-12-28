import { Queue, Worker } from "bullmq";

const queue = new Queue("else-clear");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-clear", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    await job.clearLogs();
  }
});
