import { Queue, Worker } from "bullmq";

const queue = new Queue("else-child-work");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-child-work", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    logger.child({ id: save(job.data) }).info("ok");
  }
});
