import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-unknown-job");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-unknown-job", async (job) => {
  if (job.name === "send") return send(job.data);
  ctx.sink.error(job);
});
