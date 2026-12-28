import { Queue, Worker } from "bullmq";

const queue = new Queue("else-state");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-state", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    await job.getState();
  }
});
