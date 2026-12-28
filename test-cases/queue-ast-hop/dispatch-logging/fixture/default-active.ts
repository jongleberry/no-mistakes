import { Queue, Worker } from "bullmq";

const queue = new Queue("default-active");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-active", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      await job.isActive();
  }
});
