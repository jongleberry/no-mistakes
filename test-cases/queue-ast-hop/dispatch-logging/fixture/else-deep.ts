import { Queue, Worker } from "bullmq";

const queue = new Queue("else-deep");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-deep", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    app.deps.logger.error(job.data);
  }
});
