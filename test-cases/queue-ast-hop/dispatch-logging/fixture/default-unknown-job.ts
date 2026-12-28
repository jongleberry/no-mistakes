import { Queue, Worker } from "bullmq";

const queue = new Queue("default-unknown-job");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-unknown-job", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      ctx.sink.error(job);
  }
});
