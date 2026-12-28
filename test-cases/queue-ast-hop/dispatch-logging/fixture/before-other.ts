import { Queue, Worker } from "bullmq";

const queue = new Queue("before-other");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-other", async (job) => {
  logger.save(job.data);
  if (job.name === "send") return send(job.data);
});
