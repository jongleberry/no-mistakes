import { Queue, Worker } from "bullmq";

const queue = new Queue("before-child-work");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-child-work", async (job) => {
  logger.child({ id: save(job.data) }).info("ok");
  if (job.name === "send") return send(job.data);
});
