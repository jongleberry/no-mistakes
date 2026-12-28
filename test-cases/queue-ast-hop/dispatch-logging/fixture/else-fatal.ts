import { Queue, Worker } from "bullmq";

const queue = new Queue("else-fatal");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-fatal", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    logger.fatal("unknown");
  }
});
