import { Queue, Worker } from "bullmq";

const queue = new Queue("else-child");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-child", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    logger.child({ id: job.id }).warn("unknown");
  }
});
