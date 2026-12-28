import { Queue, Worker } from "bullmq";

const queue = new Queue("default-child");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-child", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      logger.child({ id: job.id }).warn("unknown");
  }
});
