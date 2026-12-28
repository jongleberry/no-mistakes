import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-context");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-context", async (job) => {
  if (job.name === "send") return send(job.data);
  ctx.log.info(job.name);
});
