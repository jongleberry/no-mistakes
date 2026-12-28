import { Queue, Worker } from "bullmq";

const queue = new Queue("default-clear");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-clear", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      await job.clearLogs();
  }
});
