import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-console");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-console", async (job) => {
  if (job.name === "send") return send(job.data);
  console.warn("unknown");
});
