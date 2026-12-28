import { Queue, Worker } from "bullmq";

const queue = new Queue("default-deep");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-deep", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      app.deps.logger.error(job.data);
  }
});
