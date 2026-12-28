import { Queue, Worker } from "bullmq";

const queue = new Queue("default-state");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-state", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      await job.getState();
  }
});
