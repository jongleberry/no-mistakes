import { Queue, Worker } from "bullmq";

const queue = new Queue("default-nested");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-nested", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      logger.warn(save(job.data));
  }
});
