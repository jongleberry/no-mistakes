import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-plain");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-plain", async (job) => {
  if (job.name === "send") return send(job.data);
  refreshCache();
});
