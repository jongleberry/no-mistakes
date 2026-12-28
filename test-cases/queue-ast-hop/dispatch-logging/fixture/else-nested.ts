import { Queue, Worker } from "bullmq";

const queue = new Queue("else-nested");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-nested", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    logger.warn(save(job.data));
  }
});
