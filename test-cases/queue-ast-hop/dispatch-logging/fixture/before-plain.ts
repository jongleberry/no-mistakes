import { Queue, Worker } from "bullmq";

const queue = new Queue("before-plain");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-plain", async (job) => {
  refreshCache();
  if (job.name === "send") return send(job.data);
});
