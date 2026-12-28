import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-trace");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-trace", async (job) => {
  if (job.name === "send") return send(job.data);
  deps.log.trace(job.name);
});
