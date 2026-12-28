import { Queue, Worker } from "bullmq";

const queue = new Queue("default-other");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-other", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      logger.save(job.data);
  }
});
