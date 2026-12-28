import { Queue, Worker } from "bullmq";

const queue = new Queue("else-unknown-job");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-unknown-job", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    ctx.sink.error(job);
  }
});
