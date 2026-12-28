import { Queue, Worker } from "bullmq";

const queue = new Queue("default-log");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-log", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      log.warn("unknown");
  }
});
