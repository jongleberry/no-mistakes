import { Queue, Worker } from "bullmq";

const queue = new Queue("before-unknown-job");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-unknown-job", async (job) => {
  ctx.sink.error(job);
  if (job.name === "send") return send(job.data);
});
