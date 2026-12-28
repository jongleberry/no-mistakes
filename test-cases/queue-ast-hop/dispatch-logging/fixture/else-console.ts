import { Queue, Worker } from "bullmq";

const queue = new Queue("else-console");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-console", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    console.warn("unknown");
  }
});
