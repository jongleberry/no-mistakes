import { Queue, Worker } from "bullmq";

const queue = new Queue("before-nested");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-nested", async (job) => {
  logger.warn(save(job.data));
  if (job.name === "send") return send(job.data);
});
