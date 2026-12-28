import { Queue, Worker } from "bullmq";

const queue = new Queue("before-context");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-context", async (job) => {
  ctx.log.info(job.name);
  if (job.name === "send") return send(job.data);
});
