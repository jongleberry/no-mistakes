import { Queue, Worker } from "bullmq";

const queue = new Queue("default-fatal");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-fatal", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      logger.fatal("unknown");
  }
});
