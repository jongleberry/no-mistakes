import { Queue, Worker } from "bullmq";

const queue = new Queue("else-log");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-log", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    log.warn("unknown");
  }
});
