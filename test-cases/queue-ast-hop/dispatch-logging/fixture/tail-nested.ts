import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-nested");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-nested", async (job) => {
  if (job.name === "send") return send(job.data);
  logger.warn(save(job.data));
});
