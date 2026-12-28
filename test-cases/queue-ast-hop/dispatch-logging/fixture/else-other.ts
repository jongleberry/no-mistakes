import { Queue, Worker } from "bullmq";

const queue = new Queue("else-other");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-other", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    logger.save(job.data);
  }
});
