import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-child-work");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-child-work", async (job) => {
  if (job.name === "send") return send(job.data);
  logger.child({ id: save(job.data) }).info("ok");
});
