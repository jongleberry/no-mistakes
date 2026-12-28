import { Queue, Worker } from "bullmq";

const queue = new Queue("before-unknown");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-unknown", async (job) => {
  sink.warn(job.data);
  if (job.name === "send") return send(job.data);
});
