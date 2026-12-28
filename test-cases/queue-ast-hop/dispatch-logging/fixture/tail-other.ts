import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-other");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-other", async (job) => {
  if (job.name === "send") return send(job.data);
  logger.save(job.data);
});
