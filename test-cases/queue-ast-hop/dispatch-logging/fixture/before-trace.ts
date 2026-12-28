import { Queue, Worker } from "bullmq";

const queue = new Queue("before-trace");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-trace", async (job) => {
  deps.log.trace(job.name);
  if (job.name === "send") return send(job.data);
});
