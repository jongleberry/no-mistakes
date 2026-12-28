import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-log");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-log", async (job) => {
  if (job.name === "send") return send(job.data);
  log.warn("unknown");
});
