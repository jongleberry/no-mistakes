import { Queue, Worker } from "bullmq";

const queue = new Queue("before-log");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-log", async (job) => {
  log.warn("unknown");
  if (job.name === "send") return send(job.data);
});
