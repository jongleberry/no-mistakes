import { Queue, Worker } from "bullmq";

const queue = new Queue("before-console");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-console", async (job) => {
  console.warn("unknown");
  if (job.name === "send") return send(job.data);
});
